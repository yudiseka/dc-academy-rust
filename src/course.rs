//! Course & progress — rewrite dari LearnDash.
//! TIDAK mengarang daftar course/lesson. Sumber: data/courses.json (opsional).
//! Kalau file belum ada -> katalog kosong + warning, bukan data palsu.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum LessonKind {
    Text,
    Video,
    Quiz,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub kind: LessonKind,
    /// Urutan tampil. 1-based.
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub slug: String,
    pub sku: String,
    pub title: String,
    pub lessons: Vec<Lesson>,
}

impl Course {
    pub fn lesson(&self, id: &str) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }
    pub fn total(&self) -> usize {
        self.lessons.len()
    }
}

/// Progress user per course. Disimpan per user, tidak dibagikan.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Progress {
    /// lesson id yang sudah complete, unik, urut echo.
    pub completed: Vec<String>,
}

impl Progress {
    pub fn complete(&mut self, lesson_id: &str) -> bool {
        if self.completed.iter().any(|x| x == lesson_id) {
            return false;
        }
        self.completed.push(lesson_id.to_string());
        true
    }
    pub fn percent(&self, course: &Course) -> u8 {
        if course.total() == 0 {
            return 0;
        }
        let n = course
            .lessons
            .iter()
            .filter(|l| self.completed.iter().any(|c| c == &l.id))
            .count();
        ((n as f64 / course.total() as f64) * 100.0).round() as u8
    }
    pub fn is_done(&self, course: &Course) -> bool {
        course.total() > 0 && self.percent(course) == 100
    }
}

/// Sesi dev. TIDAK untuk produksi — tidak ada enkripsi/expiry nyata.
/// Produksi harus pakai session store + cookie HttpOnly + CSRF.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevSession {
    pub user_email: String,
    pub token: String,
}
