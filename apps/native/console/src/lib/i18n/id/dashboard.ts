import type { dashboard as en } from "../en/dashboard"
import type { Messages } from "../translator"

export const dashboard: Messages<typeof en> = {
  "dashboard.projects": "Proyek",
  "dashboard.projectsNote": "Dengan gelang yang belum dicetak",
  "dashboard.wristbands": "Gelang",
  "dashboard.wristbandsNote": "Dalam proses, belum diekspor",
  "dashboard.sheets": "Lembar",
  "dashboard.sheetsNote": "Diekspor dalam 30 hari terakhir",
  "dashboard.chart.title": "Lembar diekspor",
  "dashboard.chart.description": "Lembar yang diekspor per hari",
  "dashboard.chart.perDay": "{range}, per hari",
  "dashboard.chart.caption": "Lembar yang diekspor per hari, {range}",
  "dashboard.chart.timeRange": "Rentang waktu",
  "dashboard.chart.last90": "3 bulan terakhir",
  "dashboard.chart.last30": "30 hari terakhir",
  "dashboard.chart.last7": "7 hari terakhir",
  "dashboard.chart.emptyTitle": "Belum ada ekspor",
  "dashboard.chart.emptyDescription":
    "Lembar yang diekspor akan tampil di sini.",
}
