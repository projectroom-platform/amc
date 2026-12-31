-- name: find_for_update
-- in: rental_id text, member_id text
-- out: id text, due_at datetime, is_returned bool
SELECT id, due_at, returned_at IS NOT NULL AS is_returned
FROM rentals
WHERE id = :rental_id
    AND member_id = :member_id
FOR UPDATE;

-- name: find_items
-- in: rental_id text
-- out: price number, is_free bool
SELECT price, is_free
FROM rental_items
WHERE rental_id = :rental_id
ORDER BY id;

-- name: mark_returned
-- in: rental_id text, returned_at datetime, late_fee number
UPDATE rentals
SET returned_at = :returned_at,
    late_fee = :late_fee
WHERE id = :rental_id
    AND returned_at IS NULL;

-- name: find_mine
-- in: rental_id text, member_id text
-- out: id text, due_at datetime, is_returned bool
SELECT id, due_at, returned_at IS NOT NULL AS is_returned
FROM rentals
WHERE id = :rental_id
    AND member_id = :member_id;

-- name: cancel
-- in: rental_id text, member_id text
DELETE FROM rentals
WHERE id = :rental_id
    AND member_id = :member_id
    AND returned_at IS NULL;

-- name: change_due
-- in: rental_id text, member_id text, due_at datetime
UPDATE rentals
SET due_at = :due_at
WHERE id = :rental_id
    AND member_id = :member_id
    AND returned_at IS NULL;

-- name: find_state
-- in: rental_id text
-- out: id text, is_returned bool
SELECT id, returned_at IS NOT NULL AS is_returned
FROM rentals
WHERE id = :rental_id;
