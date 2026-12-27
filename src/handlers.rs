use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{Datelike, NaiveDate, NaiveTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    auth::{self, AdminUser, AuthUser},
    error::AppError,
    AppState,
};

type S = State<Arc<AppState>>;
type Res<T> = Result<T, AppError>;

/// Students may check in this many minutes before a class starts.
const CHECKIN_OPENS_MINUTES_BEFORE: i64 = 15;

fn parse_time(s: &str) -> Res<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M")
        .map_err(|_| AppError::BadRequest("time must be HH:MM".into()))
}

// ---------- auth ----------

#[derive(Deserialize)]
pub struct LoginReq {
    email: String,
    password: String,
}

#[derive(Serialize)]
pub struct LoginRes {
    token: String,
    role: String,
    name: String,
}

pub async fn login(State(st): S, Json(req): Json<LoginReq>) -> Res<Json<LoginRes>> {
    let row: Option<(i64, String, String, String)> =
        sqlx::query_as("SELECT id, name, password_hash, role FROM users WHERE email = ?1")
            .bind(req.email.trim().to_lowercase())
            .fetch_optional(&st.db)
            .await?;
    let (id, name, hash, role) = row.ok_or(AppError::Unauthorized)?;
    if !auth::verify_password(&req.password, &hash) {
        return Err(AppError::Unauthorized);
    }
    let token = auth::make_token(id, &role, &st.jwt_secret)?;
    Ok(Json(LoginRes { token, role, name }))
}

// ---------- student ----------

#[derive(Serialize, FromRow)]
pub struct TodayItem {
    schedule_id: i64,
    code: String,
    subject: String,
    start_time: String,
    end_time: String,
    /// null = not checked in yet
    status: Option<String>,
}

pub async fn my_today(State(st): S, user: AuthUser) -> Res<Json<Vec<TodayItem>>> {
    let now = Utc::now().with_timezone(&st.tz);
    let rows = sqlx::query_as::<_, TodayItem>(
        "SELECT sc.id AS schedule_id, su.code, su.name AS subject,
                sc.start_time, sc.end_time, a.status
         FROM enrollments e
         JOIN schedules sc ON sc.subject_id = e.subject_id
         JOIN subjects  su ON su.id = sc.subject_id
         LEFT JOIN attendance a
                ON a.schedule_id = sc.id AND a.student_id = e.student_id AND a.date = ?2
         WHERE e.student_id = ?1 AND sc.weekday = ?3
         ORDER BY sc.start_time",
    )
    .bind(user.id)
    .bind(now.date_naive().to_string())
    .bind(now.weekday().number_from_monday() as i64)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

pub async fn check_in(
    State(st): S,
    user: AuthUser,
    Path(schedule_id): Path<i64>,
) -> Res<StatusCode> {
    // must be enrolled in the subject this slot belongs to
    let row: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT sc.weekday, sc.start_time, sc.end_time
         FROM schedules sc
         JOIN enrollments e ON e.subject_id = sc.subject_id
         WHERE sc.id = ?1 AND e.student_id = ?2",
    )
    .bind(schedule_id)
    .bind(user.id)
    .fetch_optional(&st.db)
    .await?;
    let (weekday, start, end) = row.ok_or(AppError::NotFound)?;

    let now = Utc::now().with_timezone(&st.tz);
    if now.weekday().number_from_monday() as i64 != weekday {
        return Err(AppError::BadRequest("this class is not scheduled today".into()));
    }

    let start_s = parse_time(&start)?.num_seconds_from_midnight() as i64;
    let end_s = parse_time(&end)?.num_seconds_from_midnight() as i64;
    let now_s = now.time().num_seconds_from_midnight() as i64;
    if now_s < start_s - CHECKIN_OPENS_MINUTES_BEFORE * 60 || now_s > end_s {
        return Err(AppError::BadRequest("check-in window is closed".into()));
    }

    sqlx::query(
        "INSERT INTO attendance (student_id, schedule_id, date, status, checked_in_at)
         VALUES (?1, ?2, ?3, 'pending', ?4)",
    )
    .bind(user.id)
    .bind(schedule_id)
    .bind(now.date_naive().to_string())
    .bind(now.to_rfc3339())
    .execute(&st.db)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("already checked in".into()),
        other => other,
    })?;

    Ok(StatusCode::CREATED)
}

#[derive(Serialize, FromRow)]
pub struct HistoryItem {
    date: String,
    code: String,
    subject: String,
    status: String,
    checked_in_at: Option<String>,
}

pub async fn my_history(State(st): S, user: AuthUser) -> Res<Json<Vec<HistoryItem>>> {
    let rows = sqlx::query_as::<_, HistoryItem>(
        "SELECT a.date, su.code, su.name AS subject, a.status, a.checked_in_at
         FROM attendance a
         JOIN schedules sc ON sc.id = a.schedule_id
         JOIN subjects  su ON su.id = sc.subject_id
         WHERE a.student_id = ?1
         ORDER BY a.date DESC, sc.start_time DESC",
    )
    .bind(user.id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

// ---------- shared reads ----------

#[derive(Serialize, FromRow)]
pub struct Subject {
    id: i64,
    code: String,
    name: String,
}

pub async fn list_subjects(State(st): S, _user: AuthUser) -> Res<Json<Vec<Subject>>> {
    let rows = sqlx::query_as::<_, Subject>("SELECT id, code, name FROM subjects ORDER BY code")
        .fetch_all(&st.db)
        .await?;
    Ok(Json(rows))
}

#[derive(Serialize, FromRow)]
pub struct Schedule {
    id: i64,
    weekday: i64,
    start_time: String,
    end_time: String,
}

pub async fn list_schedules(
    State(st): S,
    _user: AuthUser,
    Path(subject_id): Path<i64>,
) -> Res<Json<Vec<Schedule>>> {
    let rows = sqlx::query_as::<_, Schedule>(
        "SELECT id, weekday, start_time, end_time FROM schedules
         WHERE subject_id = ?1 ORDER BY weekday, start_time",
    )
    .bind(subject_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

// ---------- admin: setup ----------

#[derive(Deserialize)]
pub struct CreateUserReq {
    name: String,
    email: String,
    password: String,
    role: String,
}

pub async fn create_user(
    State(st): S,
    _admin: AdminUser,
    Json(req): Json<CreateUserReq>,
) -> Res<(StatusCode, Json<serde_json::Value>)> {
    if req.role != "student" && req.role != "admin" {
        return Err(AppError::BadRequest("role must be student or admin".into()));
    }
    if req.password.len() < 8 {
        return Err(AppError::BadRequest("password must be at least 8 characters".into()));
    }
    let hash = auth::hash_password(&req.password)?;
    let res = sqlx::query(
        "INSERT INTO users (name, email, password_hash, role) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(req.name.trim())
    .bind(req.email.trim().to_lowercase())
    .bind(hash)
    .bind(&req.role)
    .execute(&st.db)
    .await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": res.last_insert_rowid() }))))
}

#[derive(Deserialize)]
pub struct CreateSubjectReq {
    code: String,
    name: String,
}

pub async fn create_subject(
    State(st): S,
    _admin: AdminUser,
    Json(req): Json<CreateSubjectReq>,
) -> Res<(StatusCode, Json<serde_json::Value>)> {
    let res = sqlx::query("INSERT INTO subjects (code, name) VALUES (?1, ?2)")
        .bind(req.code.trim())
        .bind(req.name.trim())
        .execute(&st.db)
        .await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": res.last_insert_rowid() }))))
}
fn validate_slot(req: &AddScheduleReq) -> Res<()> {
    if !(1..=7).contains(&req.weekday) {
        return Err(AppError::BadRequest("weekday must be 1 (Mon) to 7 (Sun)".into()));
    }
    if parse_time(&req.start_time)? >= parse_time(&req.end_time)? {
        return Err(AppError::BadRequest("start_time must be before end_time".into()));
    }
    Ok(())
}

pub async fn update_schedule(
    State(st): S,
    _admin: AdminUser,
    Path(id): Path<i64>,
    Json(req): Json<AddScheduleReq>,
) -> Res<StatusCode> {
    validate_slot(&req)?;
    let res = sqlx::query(
        "UPDATE schedules SET weekday = ?1, start_time = ?2, end_time = ?3 WHERE id = ?4",
    )
    .bind(req.weekday)
    .bind(&req.start_time)
    .bind(&req.end_time)
    .bind(id)
    .execute(&st.db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_schedule(
    State(st): S,
    _admin: AdminUser,
    Path(id): Path<i64>,
) -> Res<StatusCode> {
    let res = sqlx::query("DELETE FROM schedules WHERE id = ?1")
        .bind(id)
        .execute(&st.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
#[derive(Deserialize)]
pub struct AddScheduleReq {
    weekday: i64,
    start_time: String,
    end_time: String,
}

pub async fn add_schedule(
    State(st): S,
    _admin: AdminUser,
    Path(subject_id): Path<i64>,
    Json(req): Json<AddScheduleReq>,
) -> Res<(StatusCode, Json<serde_json::Value>)> {
        validate_slot(&req)?;
    let res = sqlx::query(
        "INSERT INTO schedules (subject_id, weekday, start_time, end_time) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(subject_id)
    .bind(req.weekday)
    .bind(&req.start_time)
    .bind(&req.end_time)
    .execute(&st.db)
    .await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": res.last_insert_rowid() }))))
}

#[derive(Deserialize)]
pub struct EnrollReq {
    student_id: i64,
}

pub async fn enroll(
    State(st): S,
    _admin: AdminUser,
    Path(subject_id): Path<i64>,
    Json(req): Json<EnrollReq>,
) -> Res<StatusCode> {
    sqlx::query("INSERT INTO enrollments (student_id, subject_id) VALUES (?1, ?2)")
        .bind(req.student_id)
        .bind(subject_id)
        .execute(&st.db)
        .await?;
    Ok(StatusCode::CREATED)
}

// ---------- admin: attendance ----------

#[derive(Deserialize)]
pub struct RosterQuery {
    schedule_id: i64,
    date: NaiveDate,
}

#[derive(Serialize, FromRow)]
pub struct RosterRow {
    student_id: i64,
    name: String,
    /// null = student never checked in and admin has not marked them
    status: Option<String>,
    checked_in_at: Option<String>,
}

/// Every enrolled student for one class meeting, with their self check-in / final status.
pub async fn roster(
    State(st): S,
    _admin: AdminUser,
    Query(q): Query<RosterQuery>,
) -> Res<Json<Vec<RosterRow>>> {
    let rows = sqlx::query_as::<_, RosterRow>(
        "SELECT u.id AS student_id, u.name, a.status, a.checked_in_at
         FROM schedules sc
         JOIN enrollments e ON e.subject_id = sc.subject_id
         JOIN users u ON u.id = e.student_id
         LEFT JOIN attendance a
                ON a.student_id = u.id AND a.schedule_id = sc.id AND a.date = ?2
         WHERE sc.id = ?1
         ORDER BY u.name",
    )
    .bind(q.schedule_id)
    .bind(q.date.to_string())
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct SetAttendanceReq {
    student_id: i64,
    schedule_id: i64,
    date: NaiveDate,
    status: String,
}

/// Admin confirms a pending check-in, or marks a student who never checked in.
pub async fn set_attendance(
    State(st): S,
    AdminUser(admin): AdminUser,
    Json(req): Json<SetAttendanceReq>,
) -> Res<StatusCode> {
    if !["present", "absent", "excused", "ill"].contains(&req.status.as_str()) {
        return Err(AppError::BadRequest("status must be present, absent, excused or ill".into()));
    }

    let enrolled: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM schedules sc
         JOIN enrollments e ON e.subject_id = sc.subject_id
         WHERE sc.id = ?1 AND e.student_id = ?2",
    )
    .bind(req.schedule_id)
    .bind(req.student_id)
    .fetch_optional(&st.db)
    .await?;
    if enrolled.is_none() {
        return Err(AppError::BadRequest("student is not enrolled in this subject".into()));
    }

    sqlx::query(
        "INSERT INTO attendance (student_id, schedule_id, date, status, confirmed_by, confirmed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (student_id, schedule_id, date) DO UPDATE SET
           status = excluded.status,
           confirmed_by = excluded.confirmed_by,
           confirmed_at = excluded.confirmed_at",
    )
    .bind(req.student_id)
    .bind(req.schedule_id)
    .bind(req.date.to_string())
    .bind(&req.status)
    .bind(admin.id)
    .bind(Utc::now().with_timezone(&st.tz).to_rfc3339())
    .execute(&st.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
