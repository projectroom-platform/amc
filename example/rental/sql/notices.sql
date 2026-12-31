-- name: find_all
-- out: id text, title text, posted_at datetime
SELECT id, title, posted_at
FROM notices
ORDER BY posted_at DESC;
