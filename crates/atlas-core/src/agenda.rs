//! Agenda local : rendez-vous, séances, événements, répétitions et rappels.
//!
//! Les dates sont locales (pas de fuseau) : « AAAA-MM-JJ » pour une journée
//! entière, « AAAA-MM-JJTHH:MM » sinon. C'est ce qu'on attend d'un agenda
//! personnel utilisé sur un seul fuseau horaire.

use chrono::{Datelike, Duration, Months, NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::pages::log;
use crate::util::{new_id, now};
use crate::{Actor, Atlas, Error, Result};

pub const KINDS: &[&str] = &["rdv", "seance", "autre"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Recurrence {
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    pub title: String,
    pub start: String,
    pub end: Option<String>,
    pub all_day: bool,
    pub kind: String,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub reminder_minutes: Option<i64>,
    pub recurrence: Option<Recurrence>,
}

/// Une occurrence affichée dans le calendrier (un événement répété en a plusieurs).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub event: Event,
    /// Début de cette occurrence.
    pub start: String,
    pub end: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    pub title: String,
    pub start: String,
    pub end: Option<String>,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub reminder_minutes: Option<i64>,
    pub recurrence: Option<Recurrence>,
}

fn default_kind() -> String {
    "rdv".into()
}

/// Un rappel à envoyer maintenant.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DueReminder {
    pub event_id: String,
    pub title: String,
    pub start: String,
    pub all_day: bool,
    pub location: Option<String>,
}

pub fn parse_when(s: &str) -> Result<NaiveDateTime> {
    if let Ok(dt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M") {
        return Ok(dt);
    }
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Ok(d.and_time(NaiveTime::MIN));
    }
    Err(Error::Invalid(format!("date « {s} »")))
}

fn fmt_when(dt: NaiveDateTime, all_day: bool) -> String {
    if all_day {
        dt.format("%Y-%m-%d").to_string()
    } else {
        dt.format("%Y-%m-%dT%H:%M").to_string()
    }
}

fn shift(dt: NaiveDateTime, rec: Recurrence, n: u32) -> Option<NaiveDateTime> {
    match rec {
        Recurrence::Weekly => Some(dt + Duration::weeks(n as i64)),
        // `checked_add_months` ramène au dernier jour du mois si besoin (31 → 30).
        Recurrence::Monthly => dt.checked_add_months(Months::new(n)),
        Recurrence::Yearly => dt.checked_add_months(Months::new(12 * n)),
    }
}

fn validate(input: &EventInput) -> Result<()> {
    if input.title.trim().is_empty() || input.title.chars().count() > 200 {
        return Err(Error::Invalid("titre de l’événement".into()));
    }
    let start = parse_when(&input.start)?;
    if let Some(e) = &input.end {
        if parse_when(e)? < start {
            return Err(Error::Invalid("la fin est avant le début".into()));
        }
    }
    if !KINDS.contains(&input.kind.as_str()) {
        return Err(Error::Invalid(format!("type « {} »", input.kind)));
    }
    if let Some(m) = input.reminder_minutes {
        if !(0..=60 * 24 * 14).contains(&m) {
            return Err(Error::Invalid("rappel".into()));
        }
    }
    Ok(())
}

const COLS: &str =
    r#"id, title, start, "end", all_day, kind, location, notes, reminder_minutes, recurrence"#;

fn row(r: &rusqlite::Row) -> rusqlite::Result<Event> {
    let rec: Option<String> = r.get(9)?;
    Ok(Event {
        id: r.get(0)?,
        title: r.get(1)?,
        start: r.get(2)?,
        end: r.get(3)?,
        all_day: r.get(4)?,
        kind: r.get(5)?,
        location: r.get(6)?,
        notes: r.get(7)?,
        reminder_minutes: r.get(8)?,
        recurrence: rec.and_then(|s| serde_json::from_value(serde_json::Value::String(s)).ok()),
    })
}

fn rec_str(r: Option<Recurrence>) -> Option<String> {
    r.map(|r| match r {
        Recurrence::Weekly => "weekly".to_string(),
        Recurrence::Monthly => "monthly".to_string(),
        Recurrence::Yearly => "yearly".to_string(),
    })
}

/// Occurrences d'un événement qui touchent la période [from, to].
fn occurrences(ev: &Event, from: NaiveDateTime, to: NaiveDateTime) -> Vec<Occurrence> {
    let Ok(start) = parse_when(&ev.start) else {
        return vec![];
    };
    let length = ev
        .end
        .as_deref()
        .and_then(|e| parse_when(e).ok())
        .map(|e| e - start);
    let make = |s: NaiveDateTime| Occurrence {
        event: ev.clone(),
        start: fmt_when(s, ev.all_day),
        end: length.map(|l| fmt_when(s + l, ev.all_day)),
    };
    let ends = |s: NaiveDateTime| s + length.unwrap_or(Duration::zero());
    let mut out = vec![];
    match ev.recurrence {
        None => {
            if start <= to && ends(start) >= from {
                out.push(make(start));
            }
        }
        Some(rec) => {
            // Avancer jusqu'à la période, puis énumérer (limite de sécurité).
            for n in 0..2000u32 {
                let Some(s) = shift(start, rec, n) else { break };
                if s > to {
                    break;
                }
                if ends(s) >= from {
                    out.push(make(s));
                }
            }
        }
    }
    out
}

impl Atlas {
    pub fn create_event(&self, input: EventInput, actor: &Actor) -> Result<Event> {
        validate(&input)?;
        let conn = self.conn();
        let id = new_id();
        let ts = now();
        conn.execute(
            r#"INSERT INTO events (id, title, start, "end", all_day, kind, location, notes, reminder_minutes, recurrence, created_at, updated_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)"#,
            params![
                id,
                input.title.trim(),
                input.start,
                input.end,
                input.all_day,
                input.kind,
                input.location,
                input.notes,
                input.reminder_minutes,
                rec_str(input.recurrence),
                ts
            ],
        )?;
        let ev = conn.query_row(
            &format!("SELECT {COLS} FROM events WHERE id = ?1"),
            [&id],
            row,
        )?;
        log(
            &conn,
            actor,
            "event",
            &id,
            "create",
            None,
            Some(&serde_json::to_value(&ev)?),
        )?;
        Ok(ev)
    }

    pub fn update_event(&self, id: &str, input: EventInput, actor: &Actor) -> Result<Event> {
        validate(&input)?;
        let conn = self.conn();
        let before = conn
            .query_row(
                &format!("SELECT {COLS} FROM events WHERE id = ?1 AND deleted_at IS NULL"),
                [id],
                row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("événement {id}")))?;
        conn.execute(
            r#"UPDATE events SET title = ?2, start = ?3, "end" = ?4, all_day = ?5, kind = ?6, location = ?7, notes = ?8,
               reminder_minutes = ?9, recurrence = ?10, notified_for = NULL, updated_at = ?11 WHERE id = ?1"#,
            params![
                id,
                input.title.trim(),
                input.start,
                input.end,
                input.all_day,
                input.kind,
                input.location,
                input.notes,
                input.reminder_minutes,
                rec_str(input.recurrence),
                now()
            ],
        )?;
        let after = conn.query_row(
            &format!("SELECT {COLS} FROM events WHERE id = ?1"),
            [id],
            row,
        )?;
        log(
            &conn,
            actor,
            "event",
            id,
            "update",
            Some(&serde_json::to_value(&before)?),
            Some(&serde_json::to_value(&after)?),
        )?;
        Ok(after)
    }

    pub fn delete_event(&self, id: &str, actor: &Actor) -> Result<()> {
        let conn = self.conn();
        let n = conn.execute(
            "UPDATE events SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now()],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("événement {id}")));
        }
        log(&conn, actor, "event", id, "delete", None, None)
    }

    /// Occurrences entre deux dates incluses (« AAAA-MM-JJ »), triées.
    pub fn events_between(&self, from: &str, to: &str) -> Result<Vec<Occurrence>> {
        let from_dt = parse_when(from)?;
        let to_dt = parse_when(to)?
            .date()
            .and_hms_opt(23, 59, 59)
            .unwrap_or(parse_when(to)?);
        let events: Vec<Event> = {
            let conn = self.conn();
            let mut stmt = conn.prepare(&format!(
                r#"SELECT {COLS} FROM events WHERE deleted_at IS NULL AND (recurrence IS NOT NULL OR (start <= ?2 AND COALESCE("end", start) >= ?1))"#
            ))?;
            let rows = stmt.query_map(params![from, format!("{to}T23:59")], row)?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut out: Vec<Occurrence> = events
            .iter()
            .flat_map(|e| occurrences(e, from_dt, to_dt))
            .collect();
        // Par jour, les journées entières d'abord, puis par heure.
        out.sort_by(|a, b| {
            a.start
                .get(..10)
                .cmp(&b.start.get(..10))
                .then((a.start.len() > 10).cmp(&(b.start.len() > 10)))
                .then(a.start.cmp(&b.start))
        });
        Ok(out)
    }

    /// Prochains événements à partir de maintenant.
    pub fn upcoming_events(
        &self,
        now_local: NaiveDateTime,
        limit: usize,
    ) -> Result<Vec<Occurrence>> {
        let from = now_local.date();
        let to = from + Duration::days(60);
        let all = self.events_between(
            &from.format("%Y-%m-%d").to_string(),
            &to.format("%Y-%m-%d").to_string(),
        )?;
        Ok(all
            .into_iter()
            .filter(|o| {
                let end = o.end.as_deref().unwrap_or(&o.start);
                match parse_when(end) {
                    Ok(e) if o.event.all_day => e.date() >= from,
                    Ok(e) => e >= now_local,
                    Err(_) => false,
                }
            })
            .take(limit)
            .collect())
    }

    /// Rappels à envoyer à `now_local` ; chaque occurrence n'est rappelée qu'une fois.
    /// Un rappel manqué de plus de 6 heures (ordinateur éteint) n'est pas envoyé.
    pub fn take_due_reminders(&self, now_local: NaiveDateTime) -> Result<Vec<DueReminder>> {
        let candidates: Vec<(Event, Option<String>)> = {
            let conn = self.conn();
            let mut stmt = conn.prepare(&format!(
                "SELECT {COLS}, notified_for FROM events WHERE deleted_at IS NULL AND reminder_minutes IS NOT NULL"
            ))?;
            let rows = stmt.query_map([], |r| Ok((row(r)?, r.get::<_, Option<String>>(10)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut due = vec![];
        for (ev, notified_for) in candidates {
            let lead = Duration::minutes(ev.reminder_minutes.unwrap_or(0));
            // Journée entière : rappel compté depuis 9 h le jour même.
            let window_from = now_local - Duration::days(1) - Duration::hours(6);
            let window_to = now_local + lead + Duration::days(1);
            for occ in occurrences(&ev, window_from, window_to) {
                let Ok(mut start) = parse_when(&occ.start) else {
                    continue;
                };
                if ev.all_day {
                    start = start.date().and_hms_opt(9, 0, 0).unwrap_or(start);
                }
                let fire_at = start - lead;
                let stale = now_local - fire_at > Duration::hours(6);
                if fire_at <= now_local
                    && !stale
                    && notified_for
                        .as_deref()
                        .map_or(true, |n| n < occ.start.as_str())
                {
                    due.push(DueReminder {
                        event_id: ev.id.clone(),
                        title: ev.title.clone(),
                        start: occ.start.clone(),
                        all_day: ev.all_day,
                        location: ev.location.clone(),
                    });
                    self.conn().execute(
                        "UPDATE events SET notified_for = ?2 WHERE id = ?1",
                        params![ev.id, occ.start],
                    )?;
                    break;
                }
            }
        }
        Ok(due)
    }
}

/// Jour de la semaine en français (pour les rappels).
pub fn weekday_fr(d: NaiveDate) -> &'static str {
    [
        "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
    ][d.weekday().num_days_from_monday() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> (tempfile::TempDir, Atlas) {
        let d = tempfile::tempdir().unwrap();
        let a = Atlas::open(d.path()).unwrap();
        (d, a)
    }

    fn input(title: &str, start: &str) -> EventInput {
        EventInput {
            title: title.into(),
            start: start.into(),
            end: None,
            all_day: start.len() == 10,
            kind: "rdv".into(),
            location: None,
            notes: None,
            reminder_minutes: None,
            recurrence: None,
        }
    }

    fn dt(s: &str) -> NaiveDateTime {
        parse_when(s).unwrap()
    }

    #[test]
    fn range_and_recurrence() {
        let (_d, a) = atlas();
        a.create_event(input("Médecin", "2026-12-01T14:30"), &Actor::User)
            .unwrap();
        let mut weekly = input("Anglais", "2026-12-03T18:00");
        weekly.kind = "seance".into();
        weekly.recurrence = Some(Recurrence::Weekly);
        a.create_event(weekly, &Actor::User).unwrap();
        let mut monthly = input("Loyer", "2026-01-31");
        monthly.recurrence = Some(Recurrence::Monthly);
        a.create_event(monthly, &Actor::User).unwrap();

        let dec = a.events_between("2026-12-01", "2026-12-31").unwrap();
        let titles: Vec<_> = dec
            .iter()
            .map(|o| (o.event.title.as_str(), o.start.as_str()))
            .collect();
        assert!(titles.contains(&("Médecin", "2026-12-01T14:30")));
        assert_eq!(titles.iter().filter(|t| t.0 == "Anglais").count(), 5); // 3, 10, 17, 24, 31
        assert!(titles.contains(&("Loyer", "2026-12-31")));
        let feb = a.events_between("2026-02-01", "2026-02-28").unwrap();
        assert!(
            feb.iter().any(|o| o.start == "2026-02-28"),
            "31 → dernier jour de février"
        );
        assert!(a
            .events_between("2026-11-01", "2026-11-30")
            .unwrap()
            .iter()
            .all(|o| o.event.title != "Anglais"));
    }

    #[test]
    fn validation() {
        let (_d, a) = atlas();
        assert!(a
            .create_event(input(" ", "2026-12-01"), &Actor::User)
            .is_err());
        assert!(a.create_event(input("x", "demain"), &Actor::User).is_err());
        let mut bad = input("x", "2026-12-02T10:00");
        bad.end = Some("2026-12-02T09:00".into());
        assert!(a.create_event(bad, &Actor::User).is_err());
    }

    #[test]
    fn reminders_fire_once_per_occurrence() {
        let (_d, a) = atlas();
        let mut e = input("Médecin", "2026-12-01T14:30");
        e.reminder_minutes = Some(30);
        a.create_event(e, &Actor::User).unwrap();
        assert!(a
            .take_due_reminders(dt("2026-12-01T13:59"))
            .unwrap()
            .is_empty());
        assert_eq!(
            a.take_due_reminders(dt("2026-12-01T14:00")).unwrap().len(),
            1
        );
        assert!(a
            .take_due_reminders(dt("2026-12-01T14:05"))
            .unwrap()
            .is_empty());

        let mut w = input("Anglais", "2026-12-03T18:00");
        w.reminder_minutes = Some(0);
        w.recurrence = Some(Recurrence::Weekly);
        a.create_event(w, &Actor::User).unwrap();
        assert_eq!(
            a.take_due_reminders(dt("2026-12-03T18:00")).unwrap().len(),
            1
        );
        assert_eq!(
            a.take_due_reminders(dt("2026-12-10T18:01")).unwrap().len(),
            1
        );
        // Ordinateur éteint pendant des jours : pas de rappel périmé.
        assert!(a
            .take_due_reminders(dt("2026-12-20T09:00"))
            .unwrap()
            .is_empty());

        // Journée entière : rappel à 9 h le jour même.
        let mut b = input("Anniversaire", "2026-12-12");
        b.reminder_minutes = Some(0);
        a.create_event(b, &Actor::User).unwrap();
        assert!(a
            .take_due_reminders(dt("2026-12-12T08:59"))
            .unwrap()
            .iter()
            .all(|r| r.title != "Anniversaire"));
        assert!(a
            .take_due_reminders(dt("2026-12-12T09:00"))
            .unwrap()
            .iter()
            .any(|r| r.title == "Anniversaire"));
    }

    #[test]
    fn upcoming() {
        let (_d, a) = atlas();
        a.create_event(input("Passé", "2026-12-01T08:00"), &Actor::User)
            .unwrap();
        a.create_event(input("Plus tard", "2026-12-01T20:00"), &Actor::User)
            .unwrap();
        a.create_event(input("Toute la journée", "2026-12-01"), &Actor::User)
            .unwrap();
        let up = a.upcoming_events(dt("2026-12-01T12:00"), 5).unwrap();
        let t: Vec<_> = up.iter().map(|o| o.event.title.as_str()).collect();
        assert_eq!(t, vec!["Toute la journée", "Plus tard"]);
    }
}
