#!/usr/bin/env fish
# Seeds AttenDance with random demo data through the API.
# Usage: fish seed.fish        (the server must be running)
# Optional overrides: BASE, ADMIN_EMAIL, ADMIN_PASSWORD, STUDENT_COUNT, HISTORY_DAYS

set -q BASE; or set BASE localhost:3000
set -q ADMIN_EMAIL; or set ADMIN_EMAIL peamangga@gmail.com
set -q ADMIN_PASSWORD; or set ADMIN_PASSWORD voidaltar
set -q STUDENT_COUNT; or set STUDENT_COUNT 20
set -q HISTORY_DAYS; or set HISTORY_DAYS 14

set TOKEN (curl -s $BASE/auth/login -H 'content-type: application/json' \
    -d (printf '{"email":"%s","password":"%s"}' $ADMIN_EMAIL $ADMIN_PASSWORD) | jq -r .token)
if test -z "$TOKEN" -o "$TOKEN" = null
    echo "admin login failed, check ADMIN_EMAIL / ADMIN_PASSWORD and that the server is running"
    exit 1
end

# usage: call METHOD PATH JSON_BODY
function call
    curl -s -X $argv[1] $BASE$argv[2] \
        -H "authorization: Bearer $TOKEN" \
        -H 'content-type: application/json' -d $argv[3]
end

# ---------- subjects + weekly schedule ----------
set codes MATH101 PHYS101 CS101 CS201 ENG101
set titles "Calculus I" "Physics I" "Intro to Programming" "Data Structures" "Academic English"
set slots "08:00 09:40" "10:00 11:40" "13:00 14:40" "15:00 16:40"

set subject_ids
set sched_ids
set sched_days
set sched_subj

for i in (seq (count $codes))
    set sid (call POST /admin/subjects (printf '{"code":"%s","name":"%s"}' $codes[$i] $titles[$i]) | jq -r .id)
    if test "$sid" = null -o -z "$sid"
        continue
    end
    set -a subject_ids $sid
    for day in (seq 5 | shuf -n 2)
        set idx (random 1 (count $slots))
        set slot (string split ' ' $slots[$idx])
        set sc (call POST /admin/subjects/$sid/schedules \
            (printf '{"weekday":%s,"start_time":"%s","end_time":"%s"}' $day $slot[1] $slot[2]) | jq -r .id)
        set -a sched_ids $sc
        set -a sched_days $day
        set -a sched_subj $sid
    end
end
echo "created "(count $subject_ids)" subjects, "(count $sched_ids)" schedule slots"

# ---------- students + enrollments ----------
set firsts Budi Siti Agus Dewi Rizky Putri Andi Nina Fajar Maya Dimas Lina Bayu Rani Eko Tari Hadi Sari Yoga Wulan
set lasts Santoso Wijaya Pratama Lestari Hidayat Kusuma Saputra Nugroho Rahma Setiawan

set emails
set enr_student
set enr_subject

for i in (seq $STUDENT_COUNT)
    set fn $firsts[(random 1 (count $firsts))]
    set ln $lasts[(random 1 (count $lasts))]
    set email (string lower "$fn.$ln.$i@example.com")
    set uid (call POST /admin/users \
        (printf '{"name":"%s %s","email":"%s","password":"password123","role":"student"}' $fn $ln $email) | jq -r .id)
    if test "$uid" = null -o -z "$uid"
        continue
    end
    set -a emails $email
    for subj in (printf '%s\n' $subject_ids | shuf -n 3)
        call POST /admin/subjects/$subj/enroll (printf '{"student_id":%s}' $uid) >/dev/null
        set -a enr_student $uid
        set -a enr_subject $subj
    end
end
echo "created "(count $emails)" students, "(count $enr_student)" enrollments"

# ---------- past attendance (~80% present, ~12% absent, ~8% excused, ~5% unmarked) ----------
set total 0
for d in (seq 1 $HISTORY_DAYS)
    set day_str (date -d "$d days ago" +%F)
    set wd (date -d "$d days ago" +%u)
    for k in (seq (count $sched_ids))
        test $sched_days[$k] = $wd; or continue
        for j in (seq (count $enr_student))
            test $enr_subject[$j] = $sched_subj[$k]; or continue
            if test (random 1 100) -le 5
                continue
            end
            set roll (random 1 100)
            set status present
            test $roll -gt 80; and set status absent
            test $roll -gt 92; and set status excused
            call PUT /admin/attendance \
                (printf '{"student_id":%s,"schedule_id":%s,"date":"%s","status":"%s"}' \
                    $enr_student[$j] $sched_ids[$k] $day_str $status) >/dev/null
            set total (math $total + 1)
        end
    end
end
echo "created $total attendance records over the last $HISTORY_DAYS days"

echo
echo "sample student logins (password: password123):"
for e in $emails[1..3]
    echo "  $e"
end
