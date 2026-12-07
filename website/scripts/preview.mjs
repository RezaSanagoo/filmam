import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { preview } from 'vite'

const root = fileURLToPath(new URL('../', import.meta.url))
const html = await readFile(new URL('../dist/index.html', import.meta.url), 'utf8')
const base = html.match(/data-base-path="([^"]+)"/)?.[1]

const server = await preview({ root, base })
server.printUrls()
server.bindCLIShortcuts({ print: true })
