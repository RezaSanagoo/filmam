import { createRoot, hydrateRoot } from 'react-dom/client'
import App from './App.jsx'
import './styles.css'
import './theme.css'

const root = document.getElementById('root')
const documentElement = document.documentElement
const app = <App lang={documentElement.lang} basePath={documentElement.dataset.basePath} />

if (root.firstChild) {
  hydrateRoot(root, app)
} else {
  createRoot(root).render(app)
}
