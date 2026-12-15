//! Progress store sederhana: JSON file per user. DEV_ONLY.
//! Produksi: ganti Postgres + transaksi. Tidak menyimpan rahasia/token.
use crate::course::Progress;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct ProgressStore {
    dir: PathBuf,
}

impl ProgressStore {
    pub fn new(root: &str) -> Self {
        Self {
            dir: Path::new(root).join("data/progress"),
        }
    }

    fn file(&self, user: &str) -> PathBuf {
        // sanitasi: hanya hex/@/./-/_ dari email
        let safe: String = user
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || ".@-_".contains(*c))
            .collect();
        self.dir.join(format!("{safe}.json"))
    }

    pub fn get(&self, user: &str) -> Progress {
        match fs::read_to_string(self.file(user)) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Progress::default(),
        }
    }

    pub fn save(&self, user: &str, p: &Progress) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        fs::write(self.file(user), serde_json::to_string_pretty(p).unwrap())
            .map_err(|e| e.to_string())
    }

    /// Ambil semua progres (untuk admin/dev). Map email -> Progress.
    pub fn all(&self) -> HashMap<String, Progress> {
        let mut out = HashMap::new();
        if let Ok(rd) = fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                if let Ok(s) = fs::read_to_string(e.path()) {
                    if let Ok(p) = serde_json::from_str::<Progress>(&s) {
                        out.insert(
                            e.file_name()
                                .to_string_lossy()
                                .trim_end_matches(".json")
                                .into(),
                            p,
                        );
                    }
                }
            }
        }
        out
    }
}
