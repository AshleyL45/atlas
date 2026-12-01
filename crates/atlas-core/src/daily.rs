//! Le quotidien : actions du jour, suivi, petit mot, statistiques douces.
//!
//! Principe : cocher une action écrit une seule ligne dans `habit_logs`.
//! Le tableau de bord, l'historique, le calendrier et les statistiques lisent
//! tous cette même ligne. Rien n'est jamais saisi deux fois.

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::pages::log;
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Schedule {
    /// Tous les jours.
    Daily,
    /// Certains jours de la semaine (1 = lundi … 7 = dimanche).
    Weekdays { days: Vec<u8> },
    /// Une seule fois, à une date donnée.
    Once { date: String },
}

impl Schedule {
    pub fn is_due(&self, date: NaiveDate) -> bool {
        match self {
            Schedule::Daily => true,
            Schedule::Weekdays { days } => {
                days.contains(&(date.weekday().number_from_monday() as u8))
            }
            Schedule::Once { date: d } => parse_date(d).map(|x| x == date).unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub schedule: Schedule,
    pub sort_key: f64,
    pub archived_at: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitPatch {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "crate::util::double_option")]
    pub icon: Option<Option<String>>,
    pub schedule: Option<Schedule>,
    pub sort_key: Option<f64>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayHabit {
    pub habit: Habit,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DayNote {
    pub date: String,
    pub text: String,
    pub mood: Option<String>,
    pub page_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayView {
    pub date: String,
    pub habits: Vec<DayHabit>,
    pub note: DayNote,
}

/// Une action réalisée, pour le calendrier et l'historique.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DoneEntry {
    pub date: String,
    pub habit_id: String,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HabitStats {
    pub habit_id: String,
    pub name: String,
    pub icon: Option<String>,
    /// Nombre de jours où l'action a été faite sur la période.
    pub done_days: u32,
    /// Une valeur par semaine (lundi → dimanche), de la plus ancienne à la plus récente.
    pub weekly: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub from: String,
    pub to: String,
    /// Lundi de chaque semaine couverte.
    pub weeks: Vec<String>,
    pub habits: Vec<HabitStats>,
    /// Jours où au moins une action a été faite.
    pub active_days: u32,
}

pub fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| Error::Invalid(format!("date « {s} »")))
}

fn row_to_habit(r: &rusqlite::Row) -> rusqlite::Result<Habit> {
    let schedule: String = r.get(3)?;
    Ok(Habit {
        id: r.get(0)?,
        name: r.get(1)?,
        icon: r.get(2)?,
        schedule: serde_json::from_str(&schedule).unwrap_or(Schedule::Daily),
        sort_key: r.get(4)?,
        archived_at: r.get(5)?,
    })
}

const HABIT_COLS: &str = "id, name, icon, schedule, sort_key, archived_at";

/// Actions proposées au tout premier lancement (reprises de Notion), modifiables.
const DEFAULT_HABITS: &[(&str, &str)] = &[
    ("Faire de l’anglais", "languages"),
    ("Marcher", "footprints"),
    ("Bouger un peu", "activity"),
];

impl Atlas {
    /// Crée les actions par défaut une seule fois, au premier lancement.
    pub fn seed_default_habits(&self) -> Result<()> {
        if self.setting("habitsSeeded")?.is_some() {
            return Ok(());
        }
        let count: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM habits", [], |r| r.get(0))?;
        if count == 0 {
            for (name, icon) in DEFAULT_HABITS {
                self.create_habit(
                    name,
                    Some(icon.to_string()),
                    Schedule::Daily,
                    &Actor::System,
                )?;
            }
        }
        self.set_setting("habitsSeeded", &serde_json::Value::Bool(true))
    }

    pub fn list_habits(&self, include_archived: bool) -> Result<Vec<Habit>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {HABIT_COLS} FROM habits WHERE (?1 OR archived_at IS NULL) ORDER BY sort_key, created_at"
        ))?;
        let rows = stmt.query_map([include_archived], row_to_habit)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_habit(
        &self,
        name: &str,
        icon: Option<String>,
        schedule: Schedule,
        actor: &Actor,
    ) -> Result<Habit> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(Error::Invalid("nom de l’action".into()));
        }
        let conn = self.conn();
        let max: f64 =
            conn.query_row("SELECT COALESCE(MAX(sort_key), 0) FROM habits", [], |r| {
                r.get(0)
            })?;
        let id = new_id();
        let ts = now();
        conn.execute(
            "INSERT INTO habits (id, name, icon, schedule, sort_key, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![id, name, icon, serde_json::to_string(&schedule)?, max + 1.0, ts],
        )?;
        let h = conn.query_row(
            &format!("SELECT {HABIT_COLS} FROM habits WHERE id = ?1"),
            [&id],
            row_to_habit,
        )?;
        log(
            &conn,
            actor,
            "habit",
            &id,
            "create",
            None,
            Some(&serde_json::to_value(&h)?),
        )?;
        Ok(h)
    }

    pub fn update_habit(&self, id: &str, patch: HabitPatch, actor: &Actor) -> Result<Habit> {
        let conn = self.conn();
        let before = conn
            .query_row(
                &format!("SELECT {HABIT_COLS} FROM habits WHERE id = ?1"),
                [id],
                row_to_habit,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("action {id}")))?;
        if let Some(n) = &patch.name {
            let n = n.trim();
            if n.is_empty() {
                return Err(Error::Invalid("nom de l’action".into()));
            }
            conn.execute("UPDATE habits SET name = ?2 WHERE id = ?1", params![id, n])?;
        }
        if let Some(icon) = &patch.icon {
            conn.execute(
                "UPDATE habits SET icon = ?2 WHERE id = ?1",
                params![id, icon],
            )?;
        }
        if let Some(s) = &patch.schedule {
            conn.execute(
                "UPDATE habits SET schedule = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(s)?],
            )?;
        }
        if let Some(k) = patch.sort_key {
            conn.execute(
                "UPDATE habits SET sort_key = ?2 WHERE id = ?1",
                params![id, k],
            )?;
        }
        if let Some(a) = patch.archived {
            conn.execute(
                "UPDATE habits SET archived_at = ?2 WHERE id = ?1",
                params![id, if a { Some(now()) } else { None }],
            )?;
        }
        conn.execute(
            "UPDATE habits SET updated_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        let after = conn.query_row(
            &format!("SELECT {HABIT_COLS} FROM habits WHERE id = ?1"),
            [id],
            row_to_habit,
        )?;
        log(
            &conn,
            actor,
            "habit",
            id,
            "update",
            Some(&serde_json::to_value(&before)?),
            Some(&serde_json::to_value(&after)?),
        )?;
        Ok(after)
    }

    /// Les actions d'une journée : celles prévues ce jour-là, plus celles déjà
    /// cochées (même si leur rythme a changé depuis). Les anciennes journées
    /// gardent leurs propres cases : rien n'est effacé.
    pub fn day_view(&self, date: &str) -> Result<DayView> {
        let day = parse_date(date)?;
        let habits = self.list_habits(true)?;
        let done: std::collections::HashMap<String, bool> = {
            let conn = self.conn();
            let mut stmt = conn.prepare("SELECT habit_id, done FROM habit_logs WHERE date = ?1")?;
            let rows = stmt.query_map([date], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let list = habits
            .into_iter()
            .filter(|h| {
                let logged = done.get(&h.id).copied().unwrap_or(false);
                let active_that_day = h
                    .archived_at
                    .as_deref()
                    .and_then(|a| a.get(..10))
                    .map(|a| a > date)
                    .unwrap_or(true);
                logged || (active_that_day && h.schedule.is_due(day))
            })
            .map(|h| DayHabit {
                done: done.get(&h.id).copied().unwrap_or(false),
                habit: h,
            })
            .collect();
        Ok(DayView {
            date: date.to_string(),
            habits: list,
            note: self.day_note(date)?,
        })
    }

    pub fn set_habit_done(
        &self,
        habit_id: &str,
        date: &str,
        done: bool,
        actor: &Actor,
    ) -> Result<()> {
        parse_date(date)?;
        let conn = self.conn();
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM habits WHERE id = ?1)",
            [habit_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(Error::NotFound(format!("action {habit_id}")));
        }
        conn.execute(
            "INSERT INTO habit_logs (habit_id, date, done, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(habit_id, date) DO UPDATE SET done = excluded.done, updated_at = excluded.updated_at",
            params![habit_id, date, done, now()],
        )?;
        log(
            &conn,
            actor,
            "habit_log",
            &format!("{habit_id}/{date}"),
            if done { "done" } else { "undone" },
            None,
            None,
        )
    }

    /// Actions réalisées entre deux dates incluses.
    pub fn done_entries(&self, from: &str, to: &str) -> Result<Vec<DoneEntry>> {
        parse_date(from)?;
        parse_date(to)?;
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT l.date, h.id, h.name, h.icon FROM habit_logs l JOIN habits h ON h.id = l.habit_id
             WHERE l.done = 1 AND l.date BETWEEN ?1 AND ?2 ORDER BY l.date, h.sort_key",
        )?;
        let rows = stmt.query_map(params![from, to], |r| {
            Ok(DoneEntry {
                date: r.get(0)?,
                habit_id: r.get(1)?,
                name: r.get(2)?,
                icon: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn day_note(&self, date: &str) -> Result<DayNote> {
        let conn = self.conn();
        Ok(conn
            .query_row(
                "SELECT date, text, mood, page_id FROM day_notes WHERE date = ?1",
                [date],
                |r| {
                    Ok(DayNote {
                        date: r.get(0)?,
                        text: r.get(1)?,
                        mood: r.get(2)?,
                        page_id: r.get(3)?,
                    })
                },
            )
            .optional()?
            .unwrap_or(DayNote {
                date: date.to_string(),
                ..Default::default()
            }))
    }

    /// Le petit mot est privé : seule la personne peut l'écrire.
    pub fn set_day_note(
        &self,
        date: &str,
        text: &str,
        mood: Option<String>,
        actor: &Actor,
    ) -> Result<DayNote> {
        if !matches!(actor, Actor::User) {
            return Err(Error::Invalid("le petit mot est privé".into()));
        }
        parse_date(date)?;
        let conn = self.conn();
        conn.execute(
            "INSERT INTO day_notes (date, text, mood, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(date) DO UPDATE SET text = excluded.text, mood = excluded.mood, updated_at = excluded.updated_at",
            params![date, text, mood, now()],
        )?;
        drop(conn);
        self.day_note(date)
    }

    /// Version longue du petit mot : une page privée de l'espace « journal ».
    pub fn day_note_page(&self, date: &str) -> Result<String> {
        let note = self.day_note(date)?;
        if let Some(id) = note.page_id {
            if self
                .get_page(&id)
                .map(|p| p.deleted_at.is_none())
                .unwrap_or(false)
            {
                return Ok(id);
            }
        }
        let day = parse_date(date)?;
        let title = format!("Journal du {}", french_date(day));
        let mut content = serde_json::json!({"type": "doc", "content": []});
        if !note.text.trim().is_empty() {
            content = serde_json::json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": note.text}]}]});
        }
        let page = self.create_page(
            crate::pages::NewPage {
                space: "journal".into(),
                title: Some(title),
                content: Some(content),
                content_text: Some(note.text.clone()),
                ..Default::default()
            },
            &Actor::User,
        )?;
        let conn = self.conn();
        conn.execute(
            "INSERT INTO day_notes (date, text, page_id, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(date) DO UPDATE SET page_id = excluded.page_id, updated_at = excluded.updated_at",
            params![date, note.text, page.id, now()],
        )?;
        Ok(page.id)
    }

    /// Statistiques simples et facultatives sur une période (semaines entières).
    pub fn stats(&self, from: &str, to: &str) -> Result<Stats> {
        let from_d = parse_date(from)?;
        let to_d = parse_date(to)?;
        if to_d < from_d {
            return Err(Error::Invalid("période".into()));
        }
        let first_monday =
            from_d - chrono::Duration::days(from_d.weekday().num_days_from_monday() as i64);
        let mut weeks = vec![];
        let mut w = first_monday;
        while w <= to_d {
            weeks.push(w);
            w += chrono::Duration::days(7);
        }
        let entries = self.done_entries(from, to)?;
        let habits = self.list_habits(true)?;
        let mut out = vec![];
        for h in habits {
            let mine: Vec<&DoneEntry> = entries.iter().filter(|e| e.habit_id == h.id).collect();
            if mine.is_empty() && h.archived_at.is_some() {
                continue;
            }
            let mut weekly = vec![0u32; weeks.len()];
            for e in &mine {
                if let Ok(d) = parse_date(&e.date) {
                    let idx = ((d - first_monday).num_days() / 7) as usize;
                    if let Some(slot) = weekly.get_mut(idx) {
                        *slot += 1;
                    }
                }
            }
            out.push(HabitStats {
                habit_id: h.id,
                name: h.name,
                icon: h.icon,
                done_days: mine.len() as u32,
                weekly,
            });
        }
        let mut days: Vec<&str> = entries.iter().map(|e| e.date.as_str()).collect();
        days.sort_unstable();
        days.dedup();
        Ok(Stats {
            from: from.into(),
            to: to.into(),
            weeks: weeks
                .iter()
                .map(|d| d.format("%Y-%m-%d").to_string())
                .collect(),
            habits: out,
            active_days: days.len() as u32,
        })
    }
}

pub fn french_date(d: NaiveDate) -> String {
    const MONTHS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let day = if d.day() == 1 {
        "1er".to_string()
    } else {
        d.day().to_string()
    };
    format!("{} {} {}", day, MONTHS[d.month0() as usize], d.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> (tempfile::TempDir, Atlas) {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        (d, a)
    }

    #[test]
    fn seed_once_and_toggle() {
        let (_d, a) = atlas();
        a.seed_default_habits().unwrap();
        a.seed_default_habits().unwrap();
        let hs = a.list_habits(false).unwrap();
        assert_eq!(hs.len(), 3);
        let day = a.day_view("2026-12-01").unwrap();
        assert_eq!(day.habits.len(), 3);
        a.set_habit_done(&hs[0].id, "2026-12-01", true, &Actor::User)
            .unwrap();
        assert!(a.day_view("2026-12-01").unwrap().habits[0].done);
        assert!(
            !a.day_view("2026-12-02").unwrap().habits[0].done,
            "chaque jour a ses propres cases"
        );
        let e = a.done_entries("2026-11-30", "2026-12-06").unwrap();
        assert_eq!(e.len(), 1);
    }

    #[test]
    fn schedules() {
        let (_d, a) = atlas();
        // 2026-12-01 est un mardi.
        let h = a
            .create_habit(
                "Sport",
                None,
                Schedule::Weekdays {
                    days: vec![1, 3, 5],
                },
                &Actor::User,
            )
            .unwrap();
        assert!(a.day_view("2026-12-01").unwrap().habits.is_empty());
        assert_eq!(a.day_view("2026-12-02").unwrap().habits.len(), 1);
        a.create_habit(
            "Dentiste",
            None,
            Schedule::Once {
                date: "2026-12-04".into(),
            },
            &Actor::User,
        )
        .unwrap();
        assert_eq!(a.day_view("2026-12-04").unwrap().habits.len(), 2);
        // Archivée : disparaît des jours suivants mais reste là où elle a été cochée.
        a.set_habit_done(&h.id, "2026-11-30", true, &Actor::User)
            .unwrap();
        a.update_habit(
            &h.id,
            HabitPatch {
                archived: Some(true),
                ..Default::default()
            },
            &Actor::User,
        )
        .unwrap();
        assert!(a
            .day_view("2026-11-30")
            .unwrap()
            .habits
            .iter()
            .any(|x| x.habit.id == h.id));
        assert!(!a
            .day_view("2099-01-02")
            .unwrap()
            .habits
            .iter()
            .any(|x| x.habit.id == h.id));
    }

    #[test]
    fn day_note_is_private_and_extends_to_page() {
        let (_d, a) = atlas();
        assert!(a
            .set_day_note("2026-12-01", "x", None, &Actor::Ai("claude".into()))
            .is_err());
        a.set_day_note(
            "2026-12-01",
            "Belle journée",
            Some("calme".into()),
            &Actor::User,
        )
        .unwrap();
        let id = a.day_note_page("2026-12-01").unwrap();
        assert_eq!(a.day_note_page("2026-12-01").unwrap(), id);
        let p = a.get_page(&id).unwrap();
        assert_eq!(p.space, "journal");
        assert_eq!(p.title, "Journal du 1er décembre 2026");
    }

    #[test]
    fn stats_by_week() {
        let (_d, a) = atlas();
        let h = a
            .create_habit("Lire", None, Schedule::Daily, &Actor::User)
            .unwrap();
        for d in ["2026-11-30", "2026-12-01", "2026-12-08"] {
            a.set_habit_done(&h.id, d, true, &Actor::User).unwrap();
        }
        let s = a.stats("2026-11-30", "2026-12-13").unwrap();
        assert_eq!(s.weeks, vec!["2026-11-30", "2026-12-07"]);
        assert_eq!(s.habits[0].weekly, vec![2, 1]);
        assert_eq!(s.habits[0].done_days, 3);
        assert_eq!(s.active_days, 3);
    }
}
