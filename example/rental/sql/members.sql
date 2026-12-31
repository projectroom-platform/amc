-- name: find_discount
-- in: member_id text
-- out: amount number
SELECT amount
FROM discounts
WHERE member_id = :member_id;

-- name: find_all
-- out: id text, name text
SELECT id, name
FROM members
ORDER BY id;
