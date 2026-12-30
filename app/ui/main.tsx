import { createRoot } from 'react-dom/client'
import { App } from './App.tsx'
import './styles.css'
import { startLook } from './themes.ts'

startLook()

createRoot(document.getElementById('root')!).render(<App />)
