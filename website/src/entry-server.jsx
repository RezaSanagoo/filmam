import { renderToString } from 'react-dom/server'
import App from './App.jsx'

export function render(lang, basePath) {
  return renderToString(<App lang={lang} basePath={basePath} />)
}
