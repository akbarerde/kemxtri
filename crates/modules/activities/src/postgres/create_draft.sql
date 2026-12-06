INSERT INTO activities.activities (
    organizer_id, status, visibility, name, description, location, venue, profile_media_id, banner_media_id,
    scheduled_start_at, scheduled_end_at, time_zone
) VALUES ($1, 'DRAFT', 'PRIVATE', coalesce($2, ''), $3, $4, $5, $6, $7, $8, $9, $10)
RETURNING id, revision;
