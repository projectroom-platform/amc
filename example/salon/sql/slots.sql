-- name: list_for_customer
-- in: customer_id text, from_time datetime, until datetime
-- out: id text, starts_at datetime, is_taken bool, is_mine bool
SELECT id,
    starts_at,
    booked_user_id IS NOT NULL AS is_taken,
    COALESCE(booked_user_id = :customer_id, FALSE) AS is_mine
FROM slots
WHERE starts_at > :from_time
    AND starts_at < :until
ORDER BY starts_at;

-- name: find_for_update
-- in: slot_id text
-- out: id text, starts_at datetime, booked_user_id text
SELECT id,
    starts_at,
    COALESCE(booked_user_id, '') AS booked_user_id
FROM slots
WHERE id = :slot_id
FOR UPDATE;

-- name: book_if_open
-- in: slot_id text, customer_id text, customer_name text, booked_at datetime
UPDATE slots
SET booked_user_id = :customer_id,
    booked_name = :customer_name,
    booked_at = :booked_at
WHERE id = :slot_id
    AND booked_user_id IS NULL;

-- name: cancel_mine
-- in: slot_id text, customer_id text, canceled_at datetime
UPDATE slots
SET booked_user_id = NULL,
    booked_name = NULL,
    booked_at = NULL
WHERE id = :slot_id
    AND booked_user_id = :customer_id
    AND starts_at > :canceled_at;
