//! Course & progress — rewrite dari LearnDash.
//! Sumber data: data/courses.json (dump baca-only dari LearnDash produksi).
//! TIDAK mengarang course/lesson. Harga tidak diubah.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum LessonKind {
    Text,
    Video,
    Quiz,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizQuestion {
    pub id: String,
    pub prompt: String,
    /// indeks jawaban benar (0-based)
    pub correct: usize,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quiz {
    pub pass_score: u8,
    pub questions: Vec<QuizQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gate {
    /// "token" = akses lewat query param; "enrolled" = harus terdaftar.
    pub kind: String,
    pub param: Option<String>,
    /// env var yang menyimpan nilai token (jangan hardcode di kode).
    pub value_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub kind: LessonKind,
    /// Urutan tampil. 1-based.
    pub order: usize,
    /// WP id asal (referensi, bukan dipakai untuk logika).
    #[serde(default)]
    pub wp_id: u64,
    /// Jumlah topic LearnDash asli (informasi, tidak mengarang isi).
    #[serde(default)]
    pub topics: usize,
    #[serde(default)]
    pub quiz: Option<Quiz>,
    /// Materi asli dari LearnDash (HTML ringan: paragraf). Tidak mengarang isi.
    #[serde(default)]
    pub content_html: String,
    /// Link ke lesson asli di LearnDash untuk video/topic (tidak di-embed).
    #[serde(default)]
    pub source_url: String,
    /// Video asli (YouTube ID + judul topic) dari LearnDash. Di-embed langsung.
    #[serde(default)]
    pub videos: Vec<crate::course::Video>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Video {
    pub title: String,
    pub youtube_id: String,
    /// Kuis yang melekat pada video ini (1 video = 1 kuis).
    #[serde(default)]
    pub quiz: Option<Quiz>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub slug: String,
    pub sku: String,
    pub title: String,
    pub lessons: Vec<Lesson>,
    #[serde(default)]
    pub gate: Option<Gate>,
}

impl Course {
    /// Sidik jari isi course (urutan + id lesson + video). Dipakai supaya
    /// sertifikat lama otomatis tidak valid saat admin menambah/mengubah video.
    pub fn fingerprint(&self) -> String {
        let mut s = String::new();
        for l in &self.lessons {
            s.push_str(&l.id);
            s.push(':');
            for v in &l.videos {
                s.push_str(&v.youtube_id);
                s.push(',');
            }
            s.push('|');
        }
        // hash stabil (FNV-1a 64-bit) — bukan secret, hanya penanda versi.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in s.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        format!("{:016x}", h)
    }
    pub fn lesson(&self, id: &str) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }
    pub fn total(&self) -> usize {
        self.lessons.len()
    }
    /// Override gate lewat env (token rahasia tidak disimpan di repo).
    pub fn token(&self) -> Option<String> {
        let g = self.gate.as_ref()?;
        if g.kind != "token" {
            return None;
        }
        let r = g.value_ref.as_ref()?;
        std::env::var(r.strip_prefix("env:").unwrap_or(r)).ok()
    }
}

/// Progress user per course. Disimpan per user, tidak dibagikan.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Progress {
    /// lesson id yang sudah complete, unik, urut echo.
    pub completed: Vec<String>,
    /// skor quiz terbaik per lesson id.
    #[serde(default)]
    pub quiz_scores: std::collections::BTreeMap<String, u8>,
    /// sertifikat sudah diterbitkan (saat 100% + semua quiz lulus).
    #[serde(default)]
    pub certificate: Option<Certificate>,
    /// Sidik jari tiap course saat progres terakhir disinkronkan.
    /// Progress global (satu user, banyak course) -> fp disimpan per slug.
    /// Slug yang belum ada = data lama -> dianggap masih relevan.
    #[serde(default)]
    pub course_fps: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Certificate {
    pub course_slug: String,
    pub user_email: String,
    /// Unix timestamp.
    pub issued_at: u64,
    /// 8 hex char, turunan deterministik dari course+email (bukan secret).
    pub code: String,
    /// Sidik jari isi course saat sertifikat diterbitkan. Kosong = lama.
    /// Sertifikat hanya dianggap valid bila sama dengan fingerprint course saat ini.
    #[serde(default)]
    pub course_fp: String,
}

impl Progress {
    pub fn complete(&mut self, lesson_id: &str) -> bool {
        if self.completed.iter().any(|x| x == lesson_id) {
            return false;
        }
        self.completed.push(lesson_id.to_string());
        true
    }
    pub fn record_quiz(&mut self, lesson_id: &str, score: u8) {
        let e = self.quiz_scores.entry(lesson_id.to_string()).or_insert(0);
        if score > *e {
            *e = score;
        }
    }
    pub fn percent(&self, course: &Course) -> u8 {
        if course.total() == 0 {
            return 0;
        }
        // Bila course sudah berubah sejak terakhir sinkron, progres lama
        // tidak dihitung: video baru harus ditonton untuk kembali ke 100%.
        if let Some(fp) = self.course_fps.get(&course.slug) {
            if !fp.is_empty() && fp != &course.fingerprint() {
                return 0;
            }
        }
        let n = course
            .lessons
            .iter()
            .filter(|l| self.completed.iter().any(|c| c == &l.id))
            .count();
        ((n as f64 / course.total() as f64) * 100.0).round() as u8
    }
    pub fn quizzes_passed(&self, course: &Course) -> bool {
        for l in &course.lessons {
            if let Some(q) = &l.quiz {
                if self.quiz_scores.get(&l.id).copied().unwrap_or(0) < q.pass_score {
                    return false;
                }
            }
            for (i, v) in l.videos.iter().enumerate() {
                if let Some(q) = &v.quiz {
                    let key = format!("{}#{}", l.id, i);
                    if self.quiz_scores.get(&key).copied().unwrap_or(0) < q.pass_score {
                        return false;
                    }
                }
            }
        }
        true
    }
    pub fn eligible_certificate(&self, course: &Course) -> bool {
        self.percent(course) == 100 && self.quizzes_passed(course)
    }
    /// Sinkronkan progres dengan isi course terkini.
    /// - Data lama (course_fp kosong) dicap dengan fingerprint sekarang.
    /// - Bila course berubah (video baru/diubah), lesson yang selesai dicabut
    ///   dan sertifikat dibatalkan -> user harus menonton video baru.
    /// Return true bila ada perubahan yang perlu disimpan.
    pub fn sync_with_course(&mut self, course: &Course) -> bool {
        let fp = course.fingerprint();
        match self.course_fps.get(&course.slug) {
            None => {
                self.course_fps.insert(course.slug.clone(), fp);
                return true; // cap data lama dengan fingerprint saat ini
            }
            Some(old) if old == &fp => return false,
            Some(_) => {}
        }
        // Course berubah: buang lesson selesai yang termasuk course ini.
        let valid: std::collections::HashSet<&str> =
            course.lessons.iter().map(|l| l.id.as_str()).collect();
        self.completed.retain(|c| !valid.contains(c.as_str()));
        self.course_fps.insert(course.slug.clone(), fp);
        if self
            .certificate
            .as_ref()
            .map(|c| c.course_slug == course.slug)
            .unwrap_or(false)
        {
            self.certificate = None;
        }
        true
    }
    pub fn is_done(&self, course: &Course) -> bool {
        course.total() > 0 && self.percent(course) == 100
    }
}

/// Daftar peserta yang boleh mengakses course ber-gate "enrolled".
/// Disimpan sebagai email (sudah ada untuk bonus di WordPress).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Enrollments {
    pub emails: Vec<String>,
}

impl Enrollments {
    pub fn contains(&self, email: &str) -> bool {
        self.emails.iter().any(|e| e.eq_ignore_ascii_case(email))
    }
    pub fn add(&mut self, email: &str) -> bool {
        if self.contains(email) {
            return false;
        }
        self.emails.push(email.to_lowercase());
        true
    }
}

#[cfg(test)]
mod tests_new_video_resets_progress {
    use super::*;

    fn course_with_video_titles(titles: &[&str]) -> Course {
        Course {
            slug: "c".into(),
            sku: "S".into(),
            title: "C".into(),
            lessons: vec![Lesson {
                id: "l1".into(),
                title: "L1".into(),
                kind: LessonKind::Video,
                order: 1,
                wp_id: 0,
                topics: 0,
                quiz: None,
                content_html: String::new(),
                source_url: String::new(),
                videos: titles
                    .iter()
                    .map(|t| Video {
                        title: (*t).into(),
                        youtube_id: format!("yt-{}", t),
                        quiz: None,
                    })
                    .collect(),
            }],
            gate: None,
        }
    }

    #[test]
    fn fingerprint_changes_when_video_added() {
        let a = course_with_video_titles(&["v1"]);
        let mut b = course_with_video_titles(&["v1", "v2"]);
        assert_ne!(a.fingerprint(), b.fingerprint());
        // urutan berubah juga terdeteksi
        b.lessons[0].videos.reverse();
        assert_ne!(a.fingerprint(), b.fingerprint());
    }

    #[test]
    fn new_video_lowers_percent_and_revokes_certificate() {
        let a = course_with_video_titles(&["v1"]);
        let mut p = Progress::default();
        p.sync_with_course(&a); // progres tersinkron sebelum video ditambah
        p.complete("l1");
        assert_eq!(p.percent(&a), 100);
        p.certificate = Some(crate::auth::make_certificate(&a, "u@example.com"));
        assert!(p.certificate.is_some());

        // Admin menambah video baru.
        let b = course_with_video_titles(&["v1", "v2"]);
        assert!(p.sync_with_course(&b)); // progres di-reset
        assert!(p.certificate.is_none());
        assert_eq!(p.percent(&b), 0); // perlu tonton ulang lesson

        p.complete("l1"); // menonton ulang -> penuh lagi
        assert_eq!(p.percent(&b), 100);
    }
}
