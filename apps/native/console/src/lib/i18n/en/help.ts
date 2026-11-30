/** The Help page. */
export const help = {
  "help.description":
    "How KEMXTRI Console works with your team: signing in, seeing each other's changes, and what happens offline.",
  "help.team.title": "Working together",
  "help.team.description":
    "Console keeps no business data on this PC. Everything lives on the KEMXTRI server, so everyone sees the same data.",
  "help.team.signIn": "Signing in",
  "help.team.signInText":
    "Sign in with the account your Owner gave you. The app remembers you on this PC until you choose Sign out from the account menu at the bottom of the sidebar.",
  "help.team.live": "Live changes",
  "help.team.liveText":
    "When someone else changes a customer, a document or stock, your lists update within a moment. A form you have open keeps what you typed until you save.",
  "help.team.conflict": "When two people edit the same record",
  "help.team.conflictText":
    "If someone saved first, your save is refused with “Someone else changed this”. Choose Reload to see their changes, then make your change again.",
  "help.team.offline": "When the server can’t be reached",
  "help.team.offlineText":
    "A banner says Offline. You can still read the last data you loaded, but every change is paused until the connection is back.",
  "help.team.update": "When the app asks for an update",
  "help.team.updateText":
    "If the server was updated beyond this version of Console, the app shows “Update KEMXTRI Console” and sends nothing until you install the new version. The check runs at every start and every time the connection comes back.",
  "help.team.backups": "Backups",
  "help.team.backupsText":
    "The server backs itself up every night. An Owner’s Console keeps a copy of the newest backup on this PC (Settings → Backups, Pull now).",
  "help.roles.title": "Owner and Staff",
  "help.roles.description":
    "Staff can do everything except the settings that move money or change who can sign in.",
  "help.roles.owner": "Owner",
  "help.roles.ownerText":
    "Everything, including the chart of accounts, bank accounts and opening balances, company details, publishing organizer prices, and Settings → Users.",
  "help.roles.staff": "Staff",
  "help.roles.staffText":
    "Sales, purchasing, inventory, expenses and journals, and reading the reports. Owner-only buttons are hidden.",
  "help.roles.users": "Adding people",
  "help.roles.usersText":
    "An Owner invites a person in Settings → Users. They get an email to set their password. Disabling a user signs them out right away.",
} as const
