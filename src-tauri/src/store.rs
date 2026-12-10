//! Contact storage and export. No Tauri code here, so it is easy to test.
//!
//! Data lives in one plain JSON file: `~/Documents/Simple CRM/contacts.json`.
//! Every save first copies the old file to `contacts.backup.json`, then writes
//! a temp file and renames it into place, so a crash never leaves a half file.

use rust_xlsxwriter::{Format, Workbook};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const STATUSES: [&str; 4] = ["", "Lead", "Prospect", "Client"];
pub const THEMES: [&str; 3] = ["system", "light", "dark"];
const MAX_TEXT: usize = 20_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub company: String,
    pub email: String,
    pub phone: String,
    pub status: String,
    pub follow_up: String,
    pub date: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
}

pub struct Store {
    dir: PathBuf,
    contacts: Vec<Contact>,
    load_ok: bool,
}

fn now_stamp() -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    ms.to_string()
}

fn limit(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn clean(mut c: Contact) -> Contact {
    c.name = limit(c.name.trim());
    c.company = limit(c.company.trim());
    c.email = limit(c.email.trim());
    c.phone = limit(c.phone.trim());
    c.notes = limit(&c.notes);
    if !STATUSES.contains(&c.status.as_str()) {
        c.status.clear();
    }
    if !is_iso_date(&c.follow_up) {
        c.follow_up.clear();
    }
    if !is_iso_date(&c.date) {
        c.date.clear();
    }
    if c.id.is_empty() {
        c.id = format!("c_{}", now_stamp());
    }
    if c.created_at.is_empty() {
        c.created_at = now_stamp();
    }
    if c.updated_at.is_empty() {
        c.updated_at = c.created_at.clone();
    }
    c
}

/// Reads a contact list from either `{ "contacts": [...] }` or a bare `[...]`.
/// One bad record is skipped, it does not break the whole file.
fn parse_contacts(text: &str) -> Result<Vec<Contact>, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let list = match value {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(mut o) => match o.remove("contacts") {
            Some(serde_json::Value::Array(a)) => a,
            _ => Vec::new(),
        },
        _ => return Err("unexpected file format".into()),
    };
    Ok(list
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Contact>(v).ok())
        .map(clean)
        .collect())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Stops spreadsheet apps from running a CSV cell as a formula,
/// but keeps phone numbers such as `+1 (512) 555-0142` as they are.
pub fn safe_cell(v: &str) -> String {
    let first = v.chars().next();
    let needs_guard = match first {
        Some('=') | Some('@') | Some('\t') | Some('\r') => true,
        Some('+') | Some('-') => !v[1..]
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '(' | ')' | '.' | '-')),
        _ => false,
    };
    if needs_guard {
        format!("'{v}")
    } else {
        v.to_string()
    }
}

const COLUMNS: [&str; 8] = ["Name", "Company", "Email", "Phone", "Status", "Follow-up date", "Date", "Notes"];

fn row(c: &Contact) -> [&str; 8] {
    [&c.name, &c.company, &c.email, &c.phone, &c.status, &c.follow_up, &c.date, &c.notes]
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir, contacts: Vec::new(), load_ok: false }
    }

    pub fn data_file(&self) -> PathBuf {
        self.dir.join("contacts.json")
    }
    fn backup_file(&self) -> PathBuf {
        self.dir.join("contacts.backup.json")
    }
    fn settings_file(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    pub fn load(&mut self) -> Result<Vec<Contact>, String> {
        self.load_ok = false;
        let file = self.data_file();
        let contacts = match fs::read_to_string(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("Could not read {}: {e}", file.display())),
            Ok(text) => match parse_contacts(&text) {
                Ok(list) => list,
                Err(err) => {
                    // The main file is damaged. Keep a copy of it, then use the backup.
                    let backup = fs::read_to_string(self.backup_file())
                        .ok()
                        .and_then(|t| parse_contacts(&t).ok())
                        .ok_or_else(|| format!("Could not read {}: {err}", file.display()))?;
                    let keep = self.dir.join(format!("contacts.damaged-{}.json", now_stamp()));
                    let _ = fs::copy(&file, keep);
                    backup
                }
            },
        };
        self.contacts = contacts.clone();
        self.load_ok = true;
        Ok(contacts)
    }

    pub fn save(&mut self, list: Vec<Contact>) -> Result<(), String> {
        if !self.load_ok {
            return Err("Your contacts file could not be opened, so nothing was saved. Your file was not changed.".into());
        }
        let cleaned: Vec<Contact> = list.into_iter().map(clean).collect();
        let file = self.data_file();
        if file.exists() {
            fs::copy(&file, self.backup_file()).map_err(|e| e.to_string())?;
        }
        let body = serde_json::json!({ "version": 1, "contacts": cleaned });
        let text = serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?;
        write_atomic(&file, text.as_bytes())?;
        self.contacts = cleaned;
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.contacts.len()
    }

    fn sorted(&self) -> Vec<&Contact> {
        let mut list: Vec<&Contact> = self.contacts.iter().collect();
        list.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.created_at.cmp(&a.created_at)));
        list
    }

    pub fn to_csv(&self) -> String {
        fn esc(v: &str) -> String {
            let s = safe_cell(v);
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        }
        let mut out = String::from("\u{FEFF}"); // so Excel shows accents correctly
        out.push_str(&COLUMNS.iter().map(|h| esc(h)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
        for c in self.sorted() {
            out.push_str(&row(c).iter().map(|v| esc(v)).collect::<Vec<_>>().join(","));
            out.push_str("\r\n");
        }
        out
    }

    pub fn to_xlsx(&self) -> Result<Vec<u8>, String> {
        let e = |err: rust_xlsxwriter::XlsxError| err.to_string();
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        ws.set_name("Contacts").map_err(e)?;
        let bold = Format::new().set_bold();
        let wrap = Format::new().set_text_wrap();
        for (col, h) in COLUMNS.iter().enumerate() {
            ws.write_string_with_format(0, col as u16, *h, &bold).map_err(e)?;
        }
        let rows = self.sorted();
        for (i, c) in rows.iter().enumerate() {
            for (col, v) in row(c).iter().enumerate() {
                let r = (i + 1) as u32;
                if col == 7 {
                    ws.write_string_with_format(r, col as u16, *v, &wrap).map_err(e)?;
                } else {
                    ws.write_string(r, col as u16, *v).map_err(e)?;
                }
            }
        }
        for (col, w) in [24.0, 22.0, 30.0, 18.0, 11.0, 14.0, 12.0, 60.0].iter().enumerate() {
            ws.set_column_width(col as u16, *w).map_err(e)?;
        }
        ws.set_freeze_panes(1, 0).map_err(e)?;
        ws.autofilter(0, 0, rows.len() as u32, 7).map_err(e)?;
        wb.save_to_buffer().map_err(e)
    }

    pub fn export(&self, format: &str, path: &Path) -> Result<usize, String> {
        match format {
            "xlsx" => fs::write(path, self.to_xlsx()?).map_err(|e| e.to_string())?,
            "csv" => fs::write(path, self.to_csv()).map_err(|e| e.to_string())?,
            _ => return Err("Unknown format".into()),
        }
        Ok(self.count())
    }

    pub fn theme(&self) -> String {
        let s: Settings = fs::read_to_string(self.settings_file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if THEMES.contains(&s.theme.as_str()) {
            s.theme
        } else {
            "system".into()
        }
    }

    pub fn set_theme(&self, theme: &str) -> Result<String, String> {
        if !THEMES.contains(&theme) {
            return Ok(self.theme());
        }
        let text = serde_json::to_string_pretty(&Settings { theme: theme.into() }).map_err(|e| e.to_string())?;
        write_atomic(&self.settings_file(), text.as_bytes())?;
        Ok(theme.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, date: &str) -> Contact {
        Contact { name: name.into(), date: date.into(), ..Default::default() }
    }

    #[test]
    fn save_load_round_trip_and_backup() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::new(dir.path().to_path_buf());
        assert!(s.load().unwrap().is_empty());
        s.save(vec![c("Maria", "2026-12-08")]).unwrap();
        s.save(vec![c("Maria", "2026-12-08"), c("Dave", "2026-12-10")]).unwrap();
        assert!(dir.path().join("contacts.backup.json").exists());
        let mut s2 = Store::new(dir.path().to_path_buf());
        assert_eq!(s2.load().unwrap().len(), 2);
    }

    #[test]
    fn reads_the_old_electron_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("contacts.json"),
            r#"{"version":1,"contacts":[{"id":"c_1","name":"Old","followUp":"2027-01-15","status":"Client","createdAt":"2026-12-10T19:00:00Z"}]}"#,
        )
        .unwrap();
        let mut s = Store::new(dir.path().to_path_buf());
        let list = s.load().unwrap();
        assert_eq!(list[0].follow_up, "2027-01-15");
        assert_eq!(list[0].status, "Client");
    }

    #[test]
    fn cleans_bad_values() {
        let x = clean(Contact { name: "  A  ".into(), status: "Boss".into(), follow_up: "12/01/2026".into(), ..Default::default() });
        assert_eq!(x.name, "A");
        assert_eq!(x.status, "");
        assert_eq!(x.follow_up, "");
        assert!(!x.id.is_empty());
    }

    #[test]
    fn never_overwrites_a_damaged_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("contacts.json"), "{ broken").unwrap();
        let mut s = Store::new(dir.path().to_path_buf());
        assert!(s.load().is_err());
        assert!(s.save(vec![c("New", "")]).is_err());
        assert_eq!(fs::read_to_string(dir.path().join("contacts.json")).unwrap(), "{ broken");
    }

    #[test]
    fn uses_backup_when_main_file_is_damaged() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("contacts.json"), "{ broken").unwrap();
        fs::write(dir.path().join("contacts.backup.json"), r#"{"contacts":[{"name":"Saved"}]}"#).unwrap();
        let mut s = Store::new(dir.path().to_path_buf());
        assert_eq!(s.load().unwrap()[0].name, "Saved");
    }

    #[test]
    fn csv_is_safe_and_sorted() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::new(dir.path().to_path_buf());
        s.load().unwrap();
        let mut a = c("Old", "2026-12-01");
        a.phone = "+1 (512) 555-0142".into();
        let mut b = c("New", "2026-12-10");
        b.notes = "said \"yes\", =SUM(1,1)".into();
        b.company = "=HYPERLINK(\"x\")".into();
        s.save(vec![a, b]).unwrap();
        let csv = s.to_csv();
        let lines: Vec<&str> = csv.trim_start_matches('\u{FEFF}').lines().collect();
        assert_eq!(lines[0], "Name,Company,Email,Phone,Status,Follow-up date,Date,Notes");
        assert!(lines[1].starts_with("New,\"'=HYPERLINK(\"\"x\"\")\""));
        assert!(lines[1].ends_with("\"said \"\"yes\"\", =SUM(1,1)\""));
        assert!(lines[2].contains(",+1 (512) 555-0142,"));
    }

    #[test]
    fn xlsx_is_a_valid_zip() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::new(dir.path().to_path_buf());
        s.load().unwrap();
        s.save(vec![c("Maria", "2026-12-08")]).unwrap();
        let bytes = s.to_xlsx().unwrap();
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn theme_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path().to_path_buf());
        assert_eq!(s.theme(), "system");
        s.set_theme("dark").unwrap();
        assert_eq!(s.theme(), "dark");
        s.set_theme("purple").unwrap();
        assert_eq!(s.theme(), "dark");
    }
}
