//! Conversion entre Markdown et documents de l'éditeur (JSON TipTap).
//!
//! Une IA écrit naturellement en Markdown ; Atlas stocke des documents
//! structurés. `markdown_to_doc` traduit dans un sens (titres, listes, cases à
//! cocher, tableaux, citations, encadrés `> [!NOTE]`, code, liens `[[Page]]`),
//! `doc_to_markdown` dans l'autre pour qu'une IA puisse lire une page.

use pulldown_cmark::{
    BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};
use serde_json::{json, Map, Value};

const IMPLICIT: &str = "_implicit";

fn node(kind: &str) -> Value {
    json!({ "type": kind, "content": [] })
}

fn kind_of(v: &Value) -> &str {
    v.get("type").and_then(|t| t.as_str()).unwrap_or("")
}

fn children(v: &mut Value) -> &mut Vec<Value> {
    if v.get("content").is_none() {
        v["content"] = json!([]);
    }
    v["content"].as_array_mut().expect("content")
}

fn accepts_inline(kind: &str) -> bool {
    matches!(kind, "paragraph" | "heading" | "codeBlock")
}

/// Convertit du Markdown en document. `resolve` transforme un titre `[[…]]` en
/// identifiant de page, s'il existe.
pub fn markdown_to_doc(md: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Value {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_GFM);

    let mut stack: Vec<Value> = vec![node("doc")];
    let mut marks: Vec<Value> = vec![];
    let mut in_head = false;
    let mut skip_text = 0usize;

    let push_inline = |stack: &mut Vec<Value>, inline: Value| {
        let top = stack.last_mut().expect("pile");
        if accepts_inline(kind_of(top)) {
            children(top).push(inline);
            return;
        }
        let kids = children(top);
        match kids.last_mut() {
            Some(last) if last.get(IMPLICIT).is_some() => children(last).push(inline),
            _ => {
                let mut p = node("paragraph");
                p[IMPLICIT] = json!(true);
                children(&mut p).push(inline);
                kids.push(p);
            }
        }
    };

    let close = |stack: &mut Vec<Value>| {
        if stack.len() > 1 {
            let mut done = stack.pop().expect("pile");
            if matches!(
                kind_of(&done),
                "tableCell" | "tableHeader" | "listItem" | "taskItem" | "blockquote" | "callout"
            ) && children(&mut done).is_empty()
            {
                children(&mut done).push(json!({"type": "paragraph"}));
            }
            children(stack.last_mut().expect("parent")).push(done);
        }
    };

    // Les liens [[Titre]] seraient découpés par l'analyseur (crochets) : on les
    // protège par des caractères privés, puis on les reconstitue à la fin.
    let protected = protect_wiki_links(md);
    for ev in Parser::new_ext(&protected, opts) {
        match ev {
            Event::Start(tag) => match tag {
                Tag::Paragraph => stack.push(node("paragraph")),
                Tag::Heading { level, .. } => {
                    let l = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        _ => 3,
                    };
                    let mut h = node("heading");
                    h["attrs"] = json!({ "level": l });
                    stack.push(h);
                }
                Tag::BlockQuote(kind) => match kind {
                    None => stack.push(node("blockquote")),
                    Some(k) => {
                        let variant = match k {
                            BlockQuoteKind::Note | BlockQuoteKind::Important => "info",
                            BlockQuoteKind::Tip => "note",
                            BlockQuoteKind::Warning | BlockQuoteKind::Caution => "warning",
                        };
                        let mut c = node("callout");
                        c["attrs"] = json!({ "variant": variant });
                        stack.push(c);
                    }
                },
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) if !l.is_empty() => Value::String(l.to_string()),
                        _ => Value::Null,
                    };
                    let mut c = node("codeBlock");
                    c["attrs"] = json!({ "language": lang });
                    stack.push(c);
                }
                Tag::List(start) => match start {
                    Some(n) => {
                        let mut l = node("orderedList");
                        l["attrs"] = json!({ "start": n });
                        stack.push(l);
                    }
                    None => stack.push(node("bulletList")),
                },
                Tag::Item => stack.push(node("listItem")),
                Tag::Table(_) => stack.push(node("table")),
                Tag::TableHead => {
                    in_head = true;
                    stack.push(node("tableRow"));
                }
                Tag::TableRow => stack.push(node("tableRow")),
                Tag::TableCell => {
                    let mut c = node(if in_head { "tableHeader" } else { "tableCell" });
                    c["attrs"] = json!({ "colspan": 1, "rowspan": 1, "colwidth": null });
                    stack.push(c);
                }
                Tag::Emphasis => marks.push(json!({ "type": "italic" })),
                Tag::Strong => marks.push(json!({ "type": "bold" })),
                Tag::Strikethrough => marks.push(json!({ "type": "strike" })),
                Tag::Link { dest_url, .. } => {
                    marks.push(json!({ "type": "link", "attrs": { "href": dest_url.to_string() } }))
                }
                Tag::Image { .. } => skip_text += 1,
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                    marks.pop();
                }
                TagEnd::Image => skip_text = skip_text.saturating_sub(1),
                TagEnd::TableHead => {
                    close(&mut stack);
                    in_head = false;
                }
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::BlockQuote(_)
                | TagEnd::CodeBlock
                | TagEnd::List(_)
                | TagEnd::Item
                | TagEnd::Table
                | TagEnd::TableRow
                | TagEnd::TableCell => {
                    // Un bloc de code garde son texte tel quel, sans saut final.
                    if let Some(top) = stack.last_mut() {
                        if kind_of(top) == "codeBlock" {
                            if let Some(Value::String(s)) =
                                children(top).last_mut().and_then(|t| t.get_mut("text"))
                            {
                                while s.ends_with('\n') {
                                    s.pop();
                                }
                            }
                        }
                    }
                    close(&mut stack);
                }
                _ => {}
            },
            Event::Text(t) => {
                if skip_text > 0 || t.is_empty() {
                    continue;
                }
                if stack.last().map(kind_of) == Some("codeBlock") {
                    let top = stack.last_mut().expect("pile");
                    let kids = children(top);
                    match kids.last_mut().and_then(|k| k.get_mut("text")) {
                        Some(Value::String(s)) => s.push_str(&t),
                        _ => kids.push(json!({ "type": "text", "text": t.to_string() })),
                    }
                    continue;
                }
                push_inline(&mut stack, text_node(&t, &marks));
            }
            Event::Code(t) => {
                let mut m = marks.clone();
                m.push(json!({ "type": "code" }));
                push_inline(&mut stack, text_node(&t, &m));
            }
            Event::SoftBreak => push_inline(&mut stack, text_node(" ", &marks)),
            Event::HardBreak => push_inline(&mut stack, json!({ "type": "hardBreak" })),
            Event::Rule => {
                children(stack.last_mut().expect("pile")).push(json!({ "type": "horizontalRule" }))
            }
            Event::TaskListMarker(checked) => {
                // L'élément de liste devient une case à cocher, sa liste une liste de tâches.
                if let Some(i) = stack.iter().rposition(|n| kind_of(n) == "listItem") {
                    stack[i]["type"] = json!("taskItem");
                    stack[i]["attrs"] = json!({ "checked": checked });
                    if i > 0
                        && matches!(
                            kind_of(&stack[i - 1]),
                            "bulletList" | "orderedList" | "taskList"
                        )
                    {
                        stack[i - 1]["type"] = json!("taskList");
                        if let Some(o) = stack[i - 1].as_object_mut() {
                            o.remove("attrs");
                        }
                    }
                }
            }
            Event::Html(h) | Event::InlineHtml(h) => {
                let t = h.trim();
                if !t.is_empty() && !t.starts_with("<!--") {
                    push_inline(&mut stack, text_node(t, &marks));
                }
            }
            _ => {}
        }
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    let mut doc = stack.pop().expect("doc");
    clean(&mut doc);
    finish_inline(&mut doc, resolve);
    if children(&mut doc).is_empty() {
        children(&mut doc).push(json!({ "type": "paragraph" }));
    }
    doc
}

fn text_node(t: &str, marks: &[Value]) -> Value {
    let mut n = json!({ "type": "text", "text": t });
    if !marks.is_empty() {
        n["marks"] = Value::Array(marks.to_vec());
    }
    n
}

const OPEN: char = '\u{E000}';
const CLOSE: char = '\u{E001}';

fn protect_wiki_links(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut rest = md;
    while let Some(start) = rest.find("[[") {
        let Some(len) = rest[start + 2..].find("]]") else {
            break;
        };
        let title = &rest[start + 2..start + 2 + len];
        if title.contains('\n') || title.contains('[') {
            out.push_str(&rest[..start + 2]);
            rest = &rest[start + 2..];
            continue;
        }
        out.push_str(&rest[..start]);
        out.push(OPEN);
        out.push_str(title);
        out.push(CLOSE);
        rest = &rest[start + 2 + len + 2..];
    }
    out.push_str(rest);
    out
}

/// Fusionne les morceaux de texte voisins de même mise en forme, puis
/// transforme les liens protégés en liens de page.
fn finish_inline(v: &mut Value, resolve: &dyn Fn(&str) -> Option<String>) {
    let Some(kids) = v.get_mut("content").and_then(|c| c.as_array_mut()) else {
        return;
    };
    let mut merged: Vec<Value> = vec![];
    for k in kids.drain(..) {
        if kind_of(&k) == "text" {
            if let Some(last) = merged.last_mut() {
                if kind_of(last) == "text" && last.get("marks") == k.get("marks") {
                    let add = k
                        .get("text")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
                    if let Some(Value::String(s)) = last.get_mut("text") {
                        s.push_str(&add);
                    }
                    continue;
                }
            }
        }
        merged.push(k);
    }
    let mut out: Vec<Value> = vec![];
    for mut k in merged {
        if kind_of(&k) != "text" {
            finish_inline(&mut k, resolve);
            out.push(k);
            continue;
        }
        let text = k
            .get("text")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        if !text.contains(OPEN) {
            out.push(k);
            continue;
        }
        let marks: Vec<Value> = k
            .get("marks")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        let mut rest = text.as_str();
        while let Some(a) = rest.find(OPEN) {
            let Some(b) = rest[a..].find(CLOSE).map(|b| a + b) else {
                break;
            };
            if a > 0 {
                out.push(text_node(&rest[..a], &marks));
            }
            let title = rest[a + OPEN.len_utf8()..b].trim();
            match resolve(title) {
                Some(id) if !title.is_empty() => {
                    out.push(json!({ "type": "pageLink", "attrs": { "id": id, "label": title } }))
                }
                _ => out.push(text_node(title, &marks)),
            }
            rest = &rest[b + CLOSE.len_utf8()..];
        }
        if !rest.is_empty() {
            out.push(text_node(&rest.replace([OPEN, CLOSE], ""), &marks));
        }
    }
    *v.get_mut("content")
        .and_then(|c| c.as_array_mut())
        .expect("content") = out;
}

/// Retire les marqueurs internes et les tableaux de contenu vides.
fn clean(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.remove(IMPLICIT);
        let empty = matches!(o.get("content"), Some(Value::Array(a)) if a.is_empty());
        if empty {
            o.remove("content");
        }
        if let Some(Value::Array(kids)) = o.get_mut("content") {
            kids.retain(|k| {
                !(kind_of(k) == "text"
                    && k.get("text")
                        .and_then(|t| t.as_str())
                        .is_some_and(|s| s.is_empty()))
            });
            kids.iter_mut().for_each(clean);
        }
    }
}

// ---------------------------------------------------------------- Document vers Markdown

/// Rend un document en Markdown lisible (pour qu'une IA lise une page).
pub fn doc_to_markdown(doc: &Value) -> String {
    let mut out = String::new();
    if let Some(kids) = doc.get("content").and_then(|c| c.as_array()) {
        blocks(kids, "", &mut out);
    }
    out.trim_end().to_string() + "\n"
}

fn blocks(kids: &[Value], indent: &str, out: &mut String) {
    for b in kids {
        block(b, indent, out);
    }
}

fn block(b: &Value, indent: &str, out: &mut String) {
    let kids = b
        .get("content")
        .and_then(|c| c.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    match kind_of(b) {
        "paragraph" => {
            out.push_str(indent);
            out.push_str(&inline(kids));
            out.push_str("\n\n");
        }
        "heading" => {
            let l = b
                .pointer("/attrs/level")
                .and_then(|l| l.as_u64())
                .unwrap_or(2) as usize;
            out.push_str(&format!(
                "{indent}{} {}\n\n",
                "#".repeat(l.clamp(1, 6)),
                inline(kids)
            ));
        }
        "bulletList" | "orderedList" | "taskList" => {
            let mut n = b
                .pointer("/attrs/start")
                .and_then(|s| s.as_u64())
                .unwrap_or(1);
            for item in kids {
                let marker = match (kind_of(b), kind_of(item)) {
                    (_, "taskItem") => {
                        if item
                            .pointer("/attrs/checked")
                            .and_then(|c| c.as_bool())
                            .unwrap_or(false)
                        {
                            "- [x] ".to_string()
                        } else {
                            "- [ ] ".to_string()
                        }
                    }
                    ("orderedList", _) => {
                        n += 1;
                        format!("{}. ", n - 1)
                    }
                    _ => "- ".to_string(),
                };
                let inner = item
                    .get("content")
                    .and_then(|c| c.as_array())
                    .map(|v| v.as_slice())
                    .unwrap_or(&[]);
                let mut sub = String::new();
                let pad = " ".repeat(marker.len());
                for (i, child) in inner.iter().enumerate() {
                    if i == 0 && kind_of(child) == "paragraph" {
                        let c = child
                            .get("content")
                            .and_then(|c| c.as_array())
                            .map(|v| v.as_slice())
                            .unwrap_or(&[]);
                        sub.push_str(&format!("{indent}{marker}{}\n", inline(c)));
                    } else {
                        let mut nested = String::new();
                        block(child, &format!("{indent}{pad}"), &mut nested);
                        sub.push_str(nested.trim_end_matches('\n'));
                        sub.push('\n');
                    }
                }
                if inner.is_empty() {
                    sub.push_str(&format!("{indent}{marker}\n"));
                }
                out.push_str(&sub);
            }
            out.push('\n');
        }
        "blockquote" | "callout" => {
            let mut inner = String::new();
            blocks(kids, "", &mut inner);
            if kind_of(b) == "callout" {
                let v = b
                    .pointer("/attrs/variant")
                    .and_then(|v| v.as_str())
                    .unwrap_or("info");
                let tag = match v {
                    "warning" => "WARNING",
                    "note" => "TIP",
                    "source" => "NOTE",
                    _ => "NOTE",
                };
                out.push_str(&format!("{indent}> [!{tag}]\n"));
            }
            for line in inner.trim_end().lines() {
                out.push_str(&format!("{indent}> {line}\n"));
            }
            out.push('\n');
        }
        "codeBlock" => {
            let lang = b
                .pointer("/attrs/language")
                .and_then(|l| l.as_str())
                .unwrap_or("");
            let text: String = kids
                .iter()
                .filter_map(|t| t.get("text").and_then(|s| s.as_str()))
                .collect();
            out.push_str(&format!("{indent}```{lang}\n{text}\n{indent}```\n\n"));
        }
        "horizontalRule" => out.push_str(&format!("{indent}---\n\n")),
        "image" => {
            let src = b
                .pointer("/attrs/src")
                .and_then(|s| s.as_str())
                .unwrap_or("");
            let alt = b
                .pointer("/attrs/alt")
                .and_then(|s| s.as_str())
                .unwrap_or("image");
            out.push_str(&format!("{indent}![{alt}]({src})\n\n"));
        }
        "fileAttachment" => {
            let src = b
                .pointer("/attrs/src")
                .and_then(|s| s.as_str())
                .unwrap_or("");
            let name = b
                .pointer("/attrs/name")
                .and_then(|s| s.as_str())
                .unwrap_or("Fichier");
            out.push_str(&format!("{indent}[{name}]({src})\n\n"));
        }
        "table" => {
            for (i, row) in kids.iter().enumerate() {
                let cells: Vec<String> = row
                    .get("content")
                    .and_then(|c| c.as_array())
                    .map(|cs| {
                        cs.iter()
                            .map(|c| {
                                let paras = c
                                    .get("content")
                                    .and_then(|c| c.as_array())
                                    .map(|v| v.as_slice())
                                    .unwrap_or(&[]);
                                paras
                                    .iter()
                                    .map(|p| {
                                        inline(
                                            p.get("content")
                                                .and_then(|c| c.as_array())
                                                .map(|v| v.as_slice())
                                                .unwrap_or(&[]),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" ")
                                    .replace('|', "\\|")
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                out.push_str(&format!("{indent}| {} |\n", cells.join(" | ")));
                if i == 0 {
                    out.push_str(&format!(
                        "{indent}|{}\n",
                        " --- |".repeat(cells.len().max(1))
                    ));
                }
            }
            out.push('\n');
        }
        _ => {
            if !kids.is_empty() {
                blocks(kids, indent, out);
            }
        }
    }
}

fn inline(kids: &[Value]) -> String {
    let mut s = String::new();
    for k in kids {
        match kind_of(k) {
            "text" => {
                let mut t = k
                    .get("text")
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                let marks: Vec<&Map<String, Value>> = k
                    .get("marks")
                    .and_then(|m| m.as_array())
                    .map(|m| m.iter().filter_map(|x| x.as_object()).collect())
                    .unwrap_or_default();
                for m in &marks {
                    t = match m.get("type").and_then(|x| x.as_str()) {
                        Some("bold") => format!("**{t}**"),
                        Some("italic") => format!("*{t}*"),
                        Some("strike") => format!("~~{t}~~"),
                        Some("code") => format!("`{t}`"),
                        Some("highlight") => format!("=={t}=="),
                        Some("link") => {
                            let href = m
                                .get("attrs")
                                .and_then(|a| a.get("href"))
                                .and_then(|h| h.as_str())
                                .unwrap_or("");
                            format!("[{t}]({href})")
                        }
                        _ => t,
                    };
                }
                s.push_str(&t);
            }
            "pageLink" => {
                let label = k
                    .pointer("/attrs/label")
                    .and_then(|l| l.as_str())
                    .unwrap_or("Page");
                s.push_str(&format!("[[{label}]]"));
            }
            "hardBreak" => s.push_str("  \n"),
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_round_trip() {
        let md = "# Present perfect\n\nUsed for **life experiences** and *unfinished* time.\n\n## Vocabulaire\n\n| Mot | Sens | Exemple |\n| --- | --- | --- |\n| Ever | Déjà | Have you ever been to London? |\n| Yet |  | |\n\n- [ ] Exercice 1\n- [x] Relire\n\n1. First\n2. Second\n   - nested\n\n> [!WARNING]\n> Pas de date précise.\n\nVoir [[Modaux]] et [[Inconnue]].\n\n```\nI have seen\n```\n";
        let doc = markdown_to_doc(md, &|t| (t == "Modaux").then(|| "p1".to_string()));
        let s = doc.to_string();
        assert!(
            s.contains(r#""type":"heading","attrs":{"level":1}"#)
                || s.contains(r#""attrs":{"level":1},"#),
            "{s}"
        );
        assert!(s.contains(r#""type":"taskList""#));
        assert!(s.contains(r#""checked":true"#));
        assert!(s.contains(r#""variant":"warning""#));
        assert!(
            s.contains(r#""type":"pageLink","attrs":{"id":"p1","label":"Modaux"}"#)
                || s.contains(r#""attrs":{"id":"p1","label":"Modaux"}"#)
        );
        assert!(!s.contains("_implicit"));
        assert!(!s.contains(r#""text":"""#), "pas de texte vide");
        // Le vocabulaire est bien reconnu pour les flashcards.
        let words = crate::cards::extract_vocabulary(&doc);
        assert_eq!(words.len(), 1, "la ligne sans traduction est ignorée");
        assert_eq!(
            words[0].example.as_deref(),
            Some("Have you ever been to London?")
        );
        // Et dans l'autre sens.
        let back = doc_to_markdown(&doc);
        assert!(back.contains("# Present perfect"));
        assert!(back.contains("**life experiences**"));
        assert!(back.contains("| Ever | Déjà | Have you ever been to London? |"));
        assert!(back.contains("- [x] Relire"));
        assert!(back.contains("[[Modaux]]"));
        assert!(back.contains("> [!WARNING]"));
        assert!(back.contains("```\nI have seen\n```"));
        // Une cellule vide garde un paragraphe (le document reste valide).
        assert!(s.contains(r#"{"type":"paragraph"}"#));
    }
}
