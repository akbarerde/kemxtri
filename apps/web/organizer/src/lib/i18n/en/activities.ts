export const activities = {
  "activities.title": "Activities",
  "activities.manage": "Manage Activities",
  "activities.intro":
    "Prepare an Activity as a private draft while your application is under review. Publishing, ticket sales and wristband payment need an approved organizer.",
  "activities.loadFailed": "Couldn't load Activities. Try again.",
  "activities.noAccess":
    "This organizer isn't one of yours, or your account can't manage its Activities.",
  "activities.empty": "No Activities yet. Create a draft to get started.",
  "activities.newTitle": "New Activity",
  "activities.name": "Name",
  "activities.create": "Create draft",
  "activities.createFailed": "Couldn't create the draft. Try again.",
  "activities.untitled": "Untitled draft",
  "activities.open": "Open",
  "activities.back": "Back to Activities",
  "activities.status": "Status",
  "activities.status.draft": "Draft",
  "activities.status.published": "Published",
  "activities.status.completed": "Completed",
  "activities.status.archived": "Archived",
  "activities.status.cancelled": "Cancelled",
  "activities.visibility.private": "Private",
  "activities.visibility.public": "Public",
  "activities.noSchedule": "No schedule yet",
  "activities.approvedNote":
    "This organizer is approved. You can publish when the draft is ready.",
  "activities.reviewNote":
    "This organizer isn't approved yet. You can keep preparing the draft; it stays private and can't be published or sold.",
  "activities.readOnly": "This Activity can no longer be edited here.",
  "activities.details": "Details",
  "activities.description": "Description",
  "activities.location": "Location",
  "activities.venue": "Venue",
  "activities.schedule": "Schedule",
  "activities.scheduleHelp":
    "Times are wall-clock times in the Activity's time zone. A time a daylight-saving change skips or repeats needs an exact time with an offset, for example 2027-11-07T01:30:00-05:00.",
  "activities.timeZone": "Time zone (IANA name)",
  "activities.start": "Starts",
  "activities.end": "Ends",
  "activities.utcShown": "Stored as {instant} UTC",
  "activities.tickets": "Ticket types",
  "activities.ticketsHelp":
    "Prices are in rupiah. Sale windows are in the Activity's time zone. Ticket sales open only after publication.",
  "activities.ticketsNone": "No ticket types yet.",
  "activities.ticketName": "Ticket name",
  "activities.ticketPrice": "Price (IDR)",
  "activities.ticketQuantity": "Quantity",
  "activities.saleStart": "Sale opens",
  "activities.saleEnd": "Sale closes",
  "activities.addTicket": "Add ticket type",
  "activities.removeTicket": "Remove ticket type {number}",
  "activities.media": "Photos",
  "activities.mediaHelp": "PNG, JPEG or WebP, up to 2 MB.",
  "activities.profile": "Profile photo",
  "activities.banner": "Banner",
  "activities.upload": "Upload",
  "activities.remove": "Remove",
  "activities.mediaNone": "None yet",
  "activities.mediaAlt": "{kind} of this Activity",
  "activities.wristbands": "Wristband designs",
  "activities.wristbandsHelp":
    "Design wristbands for this Activity while the draft is private. Paying for them needs an approved organizer.",
  "activities.designWristband": "Design a wristband",
  "activities.save": "Save draft",
  "activities.saved": "Draft saved.",
  "activities.publication": "Publication",
  "activities.publishVisibility": "Show in the marketplace",
  "activities.publish": "Publish",
  "activities.published": "Published.",
  "activities.setPublic": "List in the marketplace",
  "activities.setPrivate": "Remove from the marketplace",
  "activities.listingChanged": "Listing updated.",
  "activities.cantPublish": "You can't publish this Activity.",
  "activities.issue.start": "Enter a start before an end.",
  "activities.issue.end": "The end can't be before the start.",
  "activities.issue.timeZone": "Enter the time zone.",
  "activities.issue.ticketSchedule":
    "Set the start and time zone before adding ticket sale times.",
  "activities.issue.ticketName": "Every ticket type needs a name.",
  "activities.issue.ticketPrice":
    "Enter each price as a whole number of rupiah.",
  "activities.issue.ticketQuantity": "Enter each quantity as a whole number.",
  "activities.issue.ticketWindow": "Each sale must close after it opens.",
  "activities.error.generic": "Something went wrong. Try again.",
  "activities.error.forbidden":
    "Your account can't do this for this organizer.",
  "activities.error.stale":
    "Someone saved a newer version. Reload the page, then apply your changes again.",
  "activities.error.invalidText":
    "A text is too long or contains characters that aren't allowed.",
  "activities.error.tooManyTickets":
    "An Activity can have up to 20 ticket types.",
  "activities.error.invalidTicket":
    "A ticket type needs a name, a price from 0 to 100,000,000, a quantity from 1 to 1,000,000 and a sale that closes after it opens.",
  "activities.error.notDraft":
    "Only a private draft can be changed or published.",
  "activities.error.notPublished":
    "Only a published Activity can change its listing.",
  "activities.error.approvalRequired":
    "The organizer must be approved first. Your draft is safe and stays private.",
  "activities.error.nameRequired": "Give the Activity a name first.",
  "activities.error.scheduleRequired":
    "Set the start time and time zone first.",
  "activities.error.timeZone": "That isn't a valid time zone name.",
  "activities.error.localTime":
    "That time doesn't exist or happens twice in this time zone. Enter an exact time with an offset.",
  "activities.error.endBeforeStart": "The end can't be before the start.",
  "activities.error.mediaUnsupported":
    "Use a PNG, JPEG or WebP photo of up to 2 MB.",
  "activities.error.limit": "This organizer has reached its Activity limit.",
  "activities.error.invalidRequest": "Check the form and try again.",
} as const
