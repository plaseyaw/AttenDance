# AttenDance

Attendance server written in Rust (Axum + SQLite). Subjects have a weekly schedule, students check themselves in, and an admin confirms the final status.

## Setup

```bash
cp .env.example .env   # then edit the values
cargo run              # listens on 0.0.0.0:3000
```

| Variable | Description |
|---|---|
| `DATABASE_URL` | SQLite path, default `sqlite://presence.db` |
| `JWT_SECRET` | Secret used to sign login tokens (required) |
| `APP_TZ` | IANA timezone for schedules, default `Asia/Jakarta` |
| `ADMIN_EMAIL`, `ADMIN_PASSWORD` | First admin, created only when no users exist |

Migrations in `migrations/` run automatically on startup.

## How it works

1. Admin creates subjects, adds weekly schedule slots, creates students and enrolls them.
2. During a class, a student checks in. This creates an attendance record with status `pending`.
3. The admin reviews the roster and sets the final status: `present`, `absent` or `excused`. This also covers students who never checked in.

A student can check in only if they are enrolled, the class is scheduled today, and the time is between 15 minutes before the start and the end of the class. One check-in per student per class per day.

## API

All endpoints use JSON. Authenticated requests send `Authorization: Bearer <token>`.

| Method | Path | Role | Purpose |
|---|---|---|---|
| POST | `/auth/login` | public | `{email, password}` returns `{token, role, name}` |
| GET | `/me/today` | student | Today's classes with check-in status |
| GET | `/me/attendance` | student | Own attendance history |
| POST | `/schedules/:id/checkin` | student | Self check-in (`201`, `409` if already done) |
| GET | `/subjects` | any | List subjects |
| GET | `/subjects/:id/schedules` | any | List a subject's schedule slots |
| POST | `/admin/users` | admin | `{name, email, password, role}` |
| POST | `/admin/subjects` | admin | `{code, name}` |
| POST | `/admin/subjects/:id/schedules` | admin | `{weekday (1=Mon..7=Sun), start_time, end_time}` as `HH:MM` |
| POST | `/admin/subjects/:id/enroll` | admin | `{student_id}` |
| GET | `/admin/attendance?schedule_id=&date=` | admin | Roster for one class on `YYYY-MM-DD` |
| PUT | `/admin/attendance` | admin | `{student_id, schedule_id, date, status}` sets the final status |

Errors return `{"error": "message"}` with a matching HTTP status (400, 401, 403, 404, 409).

## Data model

- `users` (role: `student` or `admin`)
- `subjects`
- `schedules` (weekly slot per subject)
- `enrollments` (student to subject)
- `attendance` (one row per student, schedule and date; status `pending`, `present`, `absent` or `excused`)

## Notes

- Tokens last 12 hours and carry the user's role.
- CORS is fully open for development, so restrict it before deploying.
- Passwords are hashed with Argon2.
