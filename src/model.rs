//! Domain model. Harga tidak pernah dihitung/disetel di sini — hanya disalin dari sumber.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Course,
    Event,
    Service,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub sku: String,
    pub kind: Kind,
    pub name: String,
    pub full_name: String,
    pub category: String,
    /// Harga mentah persis dari data/produk.csv. Dilarang diubah.
    pub price_raw: String,
    pub status: String,
    pub segment: String,
    pub checkout_url: String,
    pub slug: String,
}

impl Product {
    /// Kutipan pertama "price: N" dari sumber. Tidak menebak angka.
    pub fn price_label(&self) -> String {
        self.price_raw
            .split("price:")
            .nth(1)
            .and_then(|s| s.split(|c| c == '\n' || c == '"').next())
            .map(|s| format!("Rp{}", s.trim()))
            .unwrap_or_else(|| "Lihat pilihan harga di pendaftaran".into())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Insight {
    pub tagline: String,
    pub description: String,
    pub pain: Vec<String>,
    pub benefit: Vec<String>,
    pub usp: Vec<String>,
    pub faq: Vec<(String, String)>,
    pub objections: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lead {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub product_sku: String,
    pub source: String,
}

impl Lead {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.email.contains('@')
            && !self.product_sku.trim().is_empty()
    }
}

/// Guard: controller fee relative to price. Digunakan untuk laporan, bukan mengubah harga.
pub fn fee_rate(fee: u64, price: u64) -> f64 {
    if price == 0 {
        return 0.0;
    }
    fee as f64 / price as f64
}
