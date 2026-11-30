import type { sync as en } from "../en/sync"
import type { Messages } from "../translator"

export const sync: Messages<typeof en> = {
  "sync.online": "Daring",
  "sync.offline": "Luring",
  "sync.checking": "Memeriksa server…",
  "sync.signedOut": "Belum masuk",
  "sync.menu": "Status server",
  "sync.offlineHint":
    "Studio tetap bekerja. Perubahan dikirim saat server kembali.",
  "sync.allSent": "Semua sudah terkirim.",
  "sync.pending": {
    one: "{count} item menunggu dikirim",
    other: "{count} item menunggu dikirim",
  },
  "sync.failedTitle": "Ditolak server",
  "sync.failedHint":
    "Item ini tidak diterima. Coba lagi mengirimnya ulang; Buang menghapusnya.",
  "sync.lastSync": "Terakhir terkirim {time}",
  "sync.retry": "Coba lagi",
  "sync.discard": "Buang",
  "sync.now": "Sinkronkan sekarang",
  "sync.kind.projectFacts": "Detail proyek",
  "sync.kind.wristbandFacts": "Detail gelang",
  "sync.kind.deleteFacts": "Penghapusan",
  "sync.kind.productionReturn": "Lembar dikembalikan",
  "sync.kind.productionEvent": "Lembar tercetak",
}
