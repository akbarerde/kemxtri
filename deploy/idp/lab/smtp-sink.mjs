// Local lab only: accepts every message and keeps it as a file. No relaying.
import { writeFile } from "node:fs/promises"
import { createServer } from "node:net"

let received = 0

createServer((socket) => {
  let buffer = ""
  let message = null
  const reply = (line) => socket.write(`${line}\r\n`)
  socket.setEncoding("utf8")
  socket.setTimeout(30_000, () => socket.destroy())
  socket.on("error", () => socket.destroy())
  socket.on("data", (chunk) => {
    buffer += chunk
    if (buffer.length > 1_000_000) return socket.destroy()
    let end
    while ((end = buffer.indexOf("\r\n")) >= 0) {
      const line = buffer.slice(0, end)
      buffer = buffer.slice(end + 2)
      if (message) {
        if (line !== ".") {
          message.push(line.startsWith(".") ? line.slice(1) : line)
          continue
        }
        const body = message.join("\r\n")
        message = null
        received += 1
        const name = `/mail/${Date.now()}-${received}.eml`
        void writeFile(name, body).then(
          () => reply("250 Stored"),
          () => reply("451 Not stored")
        )
        continue
      }
      const command = line.slice(0, 4).toUpperCase()
      if (command === "DATA") {
        message = []
        reply("354 End with a dot")
      } else if (command === "QUIT") {
        reply("221 Bye")
        socket.end()
      } else if (command === "AUTH") {
        reply("235 Accepted")
      } else {
        reply("250 OK")
      }
    }
  })
  reply("220 lab sink")
}).listen(2525, "0.0.0.0")
