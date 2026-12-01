//! Outil de développement : importer une banque de thèmes Notion dans un
//! dossier de données (de démonstration de préférence).
//! cargo run -p atlas-core --example import_bank -- <dossier> <fichier.md>
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(dir), Some(md)) = (args.get(1), args.get(2)) else {
        eprintln!("usage : import_bank <dossier-de-données> <banque.md>");
        std::process::exit(2);
    };
    let atlas = atlas_core::Atlas::open(dir).expect("ouverture");
    let text = std::fs::read_to_string(md).expect("lecture");
    let r = atlas
        .import_theme_bank(&text, false, &atlas_core::Actor::System)
        .expect("import");
    println!(
        "{} sujets importés, {} catégories créées, {} doublons",
        r.themes_created, r.categories_created, r.duplicates
    );
}
