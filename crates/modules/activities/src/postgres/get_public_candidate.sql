SELECT id, organizer_id, status, visibility, name, description, location, venue,
       profile_media_id, banner_media_id,
       scheduled_start_at, scheduled_end_at, time_zone, revision
FROM activities.activities
WHERE id = $1 AND status = 'PUBLISHED' AND visibility = 'PUBLIC'
  AND scheduled_start_at IS NOT NULL AND time_zone IS NOT NULL;
