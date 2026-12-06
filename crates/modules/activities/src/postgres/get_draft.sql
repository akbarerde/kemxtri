SELECT id, organizer_id, status, visibility, name, description, location, venue,
       profile_media_id, banner_media_id,
       scheduled_start_at, scheduled_end_at, time_zone, revision
FROM activities.activities
WHERE organizer_id = $1 AND id = $2 AND status = 'DRAFT' AND visibility = 'PRIVATE'
  AND name IS NOT NULL;
