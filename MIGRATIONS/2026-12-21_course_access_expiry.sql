-- Akses course dengan masa aktif.
-- Nullable = kompatibel dengan assignment lama (lifetime).
ALTER TABLE dc_user_courses
  ADD COLUMN duration_months SMALLINT NULL,
  ADD COLUMN expires_at DATETIME NULL;

-- duration_months: 1 | 3 | 6 | 12 | NULL/0 = lifetime
-- expires_at: dihitung DATE_ADD(NOW(), INTERVAL n MONTH); NULL = lifetime.
-- Akses aktif: expires_at IS NULL OR expires_at > NOW().
-- Diterapkan di DB lokal: dc_academy_dev (tanggal 2026-12-21).
