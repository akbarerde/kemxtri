UPDATE activities.activities
SET name = coalesce($4, ''), description = $5, location = $6, venue = $7, profile_media_id = $8,
    banner_media_id = $9, scheduled_start_at = $10, scheduled_end_at = $11, time_zone = $12,
    revision = revision + 1
WHERE organizer_id = $1 AND id = $2 AND revision = $3 AND status = 'DRAFT' AND visibility = 'PRIVATE'
  AND name IS NOT NULL
RETURNING revision;
