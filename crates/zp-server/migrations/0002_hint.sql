-- M3: petunjuk master password (opsional, TIDAK terenkripsi, maks 100 karakter).
ALTER TABLE account ADD COLUMN hint TEXT NOT NULL DEFAULT '';
