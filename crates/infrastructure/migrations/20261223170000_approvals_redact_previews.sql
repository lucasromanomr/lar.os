-- Overwrite the old payloads in the pages changed by this migration.
PRAGMA secure_delete = ON;

UPDATE approvals_requests
SET body = NULL,
    path = CASE WHEN instr(path, '?') > 0 THEN substr(path, 1, instr(path, '?') - 1) ELSE path END;

-- HoldAction stored the query in these notifications as well. The path param
-- may have been clipped before the query, so rebuild the message from the params.
WITH safe_params AS MATERIALIZED (
    SELECT id,
           CASE WHEN json_valid(params) THEN
               CASE WHEN json_type(params, '$[2][1]') = 'text' THEN params END
           END AS params
    FROM notifications_entries
    WHERE code = 'agent_approval_requested'
), previews AS (
    SELECT id,
           json_extract(params, '$[0][1]') AS token,
           json_extract(params, '$[1][1]') AS method,
           json_extract(params, '$[2][1]') AS target
    FROM safe_params
), paths AS (
    SELECT id, token, method,
           CASE WHEN instr(target, '?') > 0 THEN substr(target, 1, instr(target, '?') - 1)
                ELSE target END AS path
    FROM previews
)
UPDATE notifications_entries AS entry
SET params = CASE WHEN paths.path IS NOT NULL THEN json_set(entry.params, '$[2][1]', paths.path)
                  ELSE entry.params END,
    message = CASE WHEN paths.path IS NOT NULL THEN printf('%s asks to %s %s', paths.token, paths.method, paths.path)
                   WHEN instr(entry.message, '?') > 0 THEN substr(entry.message, 1, instr(entry.message, '?') - 1)
                   ELSE entry.message END
FROM paths
WHERE entry.id = paths.id;
