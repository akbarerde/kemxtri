/** The last folder Generate used, remembered on this PC. */
const FOLDER_KEY = "kemxtri.generate.folder"

export const readFolder = (): string | null => {
  try {
    return localStorage.getItem(FOLDER_KEY)
  } catch {
    return null
  }
}

export const rememberFolder = (folder: string) => {
  try {
    localStorage.setItem(FOLDER_KEY, folder)
  } catch {
    // Remembering the folder is a convenience only.
  }
}

/** The file name of a path. */
export const baseName = (path: string) => path.split(/[\\/]/).pop() ?? path
