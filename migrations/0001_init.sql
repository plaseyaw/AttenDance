CREATE TABLE users (
  id            INTEGER PRIMARY KEY,
  name          TEXT NOT NULL,
  email         TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,
  role          TEXT NOT NULL CHECK (role IN ('student', 'admin'))
);

CREATE TABLE subjects (
  id   INTEGER PRIMARY KEY,
  code TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL
);

-- weekly recurring slot: weekday 1 = Monday ... 7 = Sunday, times are local "HH:MM"
CREATE TABLE schedules (
  id         INTEGER PRIMARY KEY,
  subject_id INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  weekday    INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
  start_time TEXT NOT NULL,
  end_time   TEXT NOT NULL
);

CREATE TABLE enrollments (
  student_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  subject_id INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  PRIMARY KEY (student_id, subject_id)
);

-- one row per student per class meeting (schedule + date)
-- student check-in creates 'pending'; admin sets the final status
CREATE TABLE attendance (
  id            INTEGER PRIMARY KEY,
  student_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  schedule_id   INTEGER NOT NULL REFERENCES schedules(id) ON DELETE CASCADE,
  date          TEXT NOT NULL,                -- YYYY-MM-DD, local date
  status        TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending', 'present', 'absent', 'excused')),
  checked_in_at TEXT,                         -- NULL when admin marks without a self check-in
  confirmed_by  INTEGER REFERENCES users(id),
  confirmed_at  TEXT,
  UNIQUE (student_id, schedule_id, date)
);
