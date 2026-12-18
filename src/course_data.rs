//! Loader course dari data/courses.json. Read-only, tidak menulis sumber.
//! File contoh: data/courses.example.json (tidak di-load otomatis).
use crate::course::Course;
use crate::model::Product;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Default)]
pub struct Catalog {
    pub courses: Vec<Course>,
    pub warning: Option<String>,
}

impl Catalog {
    pub fn find(&self, slug: &str) -> Option<&Course> {
        self.courses.iter().find(|c| c.slug == slug)
    }
}

/// Muat course. Kalau file tidak ada → katalog kosong + warning.
/// `sku` dan `title` diverifikasi terhadap products bila tersedia (coğuaran data aster).
pub fn load_courses(root: &str, products: &[Product]) -> Catalog {
    let path = Path::new(root).join("data/courses.json");
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            return Catalog {
                courses: Vec::new(),
                warning: Some(format!(
                    "{} tidak ada ({}). Isi dari data/courses.example.json — tidak ada course ditampilkan sampai diisi.",
                    path.display(),
                    e
                )),
            }
        }
    };

    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum RawRoot {
        List(Vec<RawCourse>),
        Wrapped { courses: Vec<RawCourse> },
    }
    #[derive(serde::Deserialize)]
    struct RawCourse {
        slug: String,
        sku: String,
        title: String,
        lessons: Vec<RawLesson>,
        #[serde(default)]
        gate: Option<crate::course::Gate>,
    }
    #[derive(serde::Deserialize)]
    struct RawLesson {
        id: String,
        title: String,
        #[serde(default)]
        kind: String,
        #[serde(default)]
        order: usize,
        #[serde(default)]
        wp_id: u64,
        #[serde(default)]
        topics: usize,
        #[serde(default)]
        quiz: Option<crate::course::Quiz>,
        #[serde(default)]
        content_html: String,
        #[serde(default)]
        source_url: String,
        #[serde(default)]
        videos: Vec<crate::course::Video>,
    }

    let parsed: RawRoot = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            return Catalog {
                courses: Vec::new(),
                warning: Some(format!("{} JSON invalid: {}", path.display(), e)),
            }
        }
    };
    let raws: Vec<RawCourse> = match parsed {
        RawRoot::List(v) => v,
        RawRoot::Wrapped { courses } => courses,
    };

    let by_sku: HashMap<&str, &Product> = products.iter().map(|p| (p.sku.as_str(), p)).collect();
    let mut courses = Vec::new();
    let mut warn = Vec::new();

    for r in raws {
        if !by_sku.contains_key(r.sku.as_str()) {
            warn.push(format!(
                "SKU {} tidak ada di produk.csv — course dilewati",
                r.sku
            ));
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        let mut lessons = Vec::new();
        for l in r.lessons {
            if !seen.insert(l.id.clone()) {
                warn.push(format!("lesson duplikat {} di {}", l.id, r.slug));
                continue;
            }
            let kind = match l.kind.as_str() {
                "video" => crate::course::LessonKind::Video,
                "quiz" => crate::course::LessonKind::Quiz,
                _ => crate::course::LessonKind::Text,
            };
            lessons.push(crate::course::Lesson {
                id: l.id,
                title: l
                    .title
                    .replace("&amp;", "&")
                    .replace("&#038;", "&")
                    .replace("&quot;", "\"")
                    .replace("&#8211;", "–")
                    .replace("&#8217;", "’"),
                kind,
                order: if l.order == 0 {
                    lessons.len() + 1
                } else {
                    l.order
                },
                wp_id: l.wp_id,
                topics: l.topics,
                quiz: l.quiz,
                content_html: l.content_html,
                source_url: l.source_url,
                videos: l.videos,
            });
        }
        lessons.sort_by_key(|l| l.order);
        courses.push(Course {
            slug: r.slug,
            sku: r.sku,
            title: r.title,
            lessons,
            gate: r.gate,
        });
    }

    Catalog {
        courses,
        warning: if warn.is_empty() {
            None
        } else {
            Some(warn.join("; "))
        },
    }
}
