# Struktur Database AttenDance

Database sistem presensi *AttenDance* menggunakan *SQLite* dan terdiri dari *5 tabel utama* yang saling berelasi.

---

## 1. Daftar Tabel & Atribut

### A. Tabel users
Menyimpan data akun pengguna sistem (mahasiswa dan admin).

| Kolom | Tipe Data | Keterangan / Constraint |
| :--- | :--- | :--- |
| id | INTEGER | *Primary Key* |
| name | TEXT | NOT NULL — Nama lengkap pengguna |
| email | TEXT | NOT NULL, UNIQUE — Email login pengguna |
| password_hash | TEXT | NOT NULL — Kata sandi terenkripsi |
| role | TEXT | NOT NULL, CHECK ('student' atau 'admin') |

---

### B. Tabel subjects
Menyimpan data mata kuliah yang tersedia.

| Kolom | Tipe Data | Keterangan / Constraint |
| :--- | :--- | :--- |
| id | INTEGER | *Primary Key* |
| code | TEXT | NOT NULL, UNIQUE — Kode mata kuliah |
| name | TEXT | NOT NULL — Nama mata kuliah |

---

### C. Tabel schedules
Menyimpan jadwal pertemuan rutin mingguan untuk setiap mata kuliah.

| Kolom | Tipe Data | Keterangan / Constraint |
| :--- | :--- | :--- |
| id | INTEGER | *Primary Key* |
| subject_id | INTEGER | *Foreign Key* ke subjects(id) (ON DELETE CASCADE) |
| weekday | INTEGER | NOT NULL, CHECK (1 = Senin s.d. 7 = Minggu) |
| start_time | TEXT | NOT NULL — Jam mulai kelas (HH:MM) |
| end_time | TEXT | NOT NULL — Jam selesai kelas (HH:MM) |

---

### D. Tabel enrollments
Tabel penghubung (junction table) untuk relasi Many-to-Many antara mahasiswa dan mata kuliah yang diambil.

| Kolom | Tipe Data | Keterangan / Constraint |
| :--- | :--- | :--- |
| student_id | INTEGER | *Composite Primary Key* & *Foreign Key* ke users(id) (ON DELETE CASCADE) |
| subject_id | INTEGER | *Composite Primary Key* & *Foreign Key* ke subjects(id) (ON DELETE CASCADE) |

---

### E. Tabel attendance
Mencatat status kehadiran mahasiswa pada setiap sesi jadwal kelas (unik per kombinasi student_id, schedule_id, dan date).

| Kolom | Tipe Data | Keterangan / Constraint |
| :--- | :--- | :--- |
| id | INTEGER | *Primary Key* |
| student_id | INTEGER | *Foreign Key* ke users(id) (ON DELETE CASCADE) |
| schedule_id | INTEGER | *Foreign Key* ke schedules(id) (ON DELETE CASCADE) |
| date | TEXT | NOT NULL — Tanggal pertemuan (YYYY-MM-DD) |
| status | TEXT | NOT NULL, default 'pending', CHECK ('pending', 'present', 'absent', 'excused') |
| checked_in_at | TEXT | Waktu mahasiswa melakukan self check-in (NULL jika langsung diisi admin) |
| confirmed_by | INTEGER | *Foreign Key* ke users(id) — Admin yang memvalidasi kehadiran |
| confirmed_at | TEXT | Waktu konfirmasi kehadiran oleh admin |

---

## 2. Ringkasan Relasi Antar Tabel

1. *subjects $\rightarrow$ schedules (One-to-Many):* Satu mata kuliah dapat memiliki satu atau lebih jadwal pertemuan mingguan.
2. *users $\leftrightarrow$ subjects (Many-to-Many melalui enrollments):* Satu mahasiswa dapat mengambil banyak mata kuliah, dan satu mata kuliah dapat diambil oleh banyak mahasiswa.
3. *users $\rightarrow$ attendance (One-to-Many):* Satu mahasiswa memiliki banyak catatan kehadiran, dan satu admin dapat memvalidasi banyak kehadiran (confirmed_by).
4. *schedules $\rightarrow$ attendance (One-to-Many):* Satu jadwal pertemuan mencatat banyak data presensi mahasiswa.
