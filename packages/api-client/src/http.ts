export interface ClientConfig {
  baseUrl: string
  getToken: () => string | null
  deviceId: string
  onSignedOut: () => void
}

let options: ClientConfig | undefined

export function configure(config: ClientConfig) {
  options = { ...config, baseUrl: config.baseUrl.replace(/\/+$/, "") }
}

export function clientConfig() {
  if (!options)
    throw new Error("Configure the KEMXTRI API client before using it.")
  return options
}

export function requestHeaders(config: ClientConfig) {
  const headers = new Headers({ "x-device-id": config.deviceId })
  const token = config.getToken()
  if (token) headers.set("authorization", `Bearer ${token}`)
  return headers
}
