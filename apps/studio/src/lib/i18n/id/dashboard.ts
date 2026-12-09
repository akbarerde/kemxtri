import type { dashboard as en } from "../en/dashboard"
import type { Messages } from "../translator"

export const dashboard: Messages<typeof en> = {
  "dashboard.projects": "Proyek",
  "dashboard.projectsNote": "Dengan gelang yang belum dicetak",
  "dashboard.wristbands": "Gelang",
  "dashboard.wristbandsNote": "Dalam proses, belum diekspor",
  "dashboard.sheets": "Lembar",
  "dashboard.sheetsNote": "Dihasilkan dalam 30 hari terakhir",
  "dashboard.summaryProjects": "{count} proyek aktif",
  "dashboard.summaryInProgress": "{count} dalam proses",
  "dashboard.summaryReady": "{count} siap dihasilkan",
  "dashboard.summaryCodes": "{count} kode diterbitkan",
  "dashboard.chart.unavailable": "Chart tidak tersedia saat ini.",
  "dashboard.emptyCta": "Buat proyek pertama Anda",
  "dashboard.chart.title": "Gelang yang dihasilkan",
  "dashboard.chart.description": "Dihasilkan per hari",
  "dashboard.chart.perDay": "{range}, per hari",
  "dashboard.chart.caption": "Dihasilkan per hari, {range}; hari tanpa gelang yang dihasilkan dihilangkan",
  "dashboard.chart.total": "{total} dihasilkan · puncak {peak} pada {day}",
  "dashboard.chart.timeRange": "Rentang waktu",
  "dashboard.chart.last90": "3 bulan terakhir",
  "dashboard.chart.last30": "30 hari terakhir",
  "dashboard.chart.last7": "7 hari terakhir",
  "dashboard.chart.emptyTitle": "Belum ada gelang yang dihasilkan",
  "dashboard.chart.emptyDescription":
    "Gelang yang dihasilkan akan tampil di sini.",
}
