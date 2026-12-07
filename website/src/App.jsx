import { motion, useReducedMotion } from 'framer-motion';
import { ArrowDownRight, ArrowRight, AudioLines, ChevronDown, Code2, EyeOff, Film, FolderSearch, GitFork as Github, Globe2, Languages, MonitorPlay, Play, Search, Settings2, Sparkles, Subtitles } from 'lucide-react';
import { content } from './content';

const repo = 'https://github.com/RezaSanagoo/filmam';
const download = `${repo}/releases`;
const icons = { scan: FolderSearch, metadata: Sparkles, library: Search, player: MonitorPlay, subtitles: Subtitles, progress: Play, hidden: EyeOff, appearance: Settings2, language: Languages };

function Button({ href, children, secondary = false, className = '' }) {
  return <a className={`button ${secondary ? 'button-secondary' : 'button-primary'} ${className}`} href={href}>{children}<ArrowRight size={17} aria-hidden="true" /></a>;
}

function Wordmark({ basePath }) {
  return <a href="#top" className="wordmark" aria-label="Filmam"><img src={`${basePath}icon.png`} alt="" /><span>filmam<span className="wordmark-dot">.</span></span></a>;
}

function SectionHeading({ eyebrow, title, description }) {
  return <div className="section-heading"><span className="eyebrow"><span/> {eyebrow}</span><h2>{title}</h2>{description && <p>{description}</p>}</div>;
}

export default function App({ lang = 'en', basePath = '/' }) {
  const t = content[lang] || content.en;
  const fa = lang === 'fa';
  const reducedMotion = useReducedMotion();
  const languageHref = fa ? basePath : `${basePath}fa/`;
  return <div id="top" lang={lang} dir={fa ? 'rtl' : 'ltr'}>
    <a className="skip-link" href="#main">{t.nav.skip}</a>
    <header className="site-header"><div className="container header-inner"><Wordmark basePath={basePath}/><nav aria-label={fa ? 'ناوبری اصلی' : 'Main navigation'}><a href="#features">{t.nav.features}</a><a href="#experience">{fa ? 'تجربه فیلمام' : 'Experience'}</a><a href="#source">{t.nav.source}</a></nav><div className="header-actions"><a className="language" href={languageHref} aria-label={t.nav.languageLabel}><Globe2 size={16}/>{t.nav.language}</a><a className="header-download" href={download}>{t.nav.download}<ArrowDownRight size={15}/></a></div></div></header>
    <main id="main">
      <section className="hero"><div className="hero-orbit orbit-one"/><div className="hero-orbit orbit-two"/><div className="container hero-inner"><div className="hero-copy min-w-0"><div className="hero-tag"><span className="tag-dot"/>{t.hero.eyebrow}</div><h1>{t.hero.title}<br/><em>{t.hero.accent}</em></h1><p>{t.hero.description}</p><div className="hero-actions flex flex-wrap"><Button href={download}>{t.hero.download}</Button><Button href={repo} secondary><Github size={18}/>{t.hero.source}</Button></div><div className="hero-platform"><span className="windows-mark">⊞</span>{t.hero.platform}</div></div><div className="hero-visual"><div className="visual-glow"/><div className="visual-topline"><span>YOUR COLLECTION, BEAUTIFULLY ORGANIZED</span><span>✳</span></div><img className="app-screenshot hero-screenshot" src={`${basePath}screenshots/home.png`} alt={t.preview.items.find(item => item.id === 'home').alt} width="1320" height="869" fetchPriority="high"/><div className="visual-caption"><span>FILMAM / WINDOWS</span><span>{fa ? 'تصویر واقعی برنامه' : 'ACTUAL APP SCREENSHOT'}</span></div><div className="floating-note"><span className="floating-icon"><AudioLines size={19}/></span><span><strong>{fa ? 'آماده تماشا' : 'Ready when you are'}</strong><small>{fa ? 'داستان بعدی را پیدا کن' : 'Find your next story'}</small></span></div></div></div><div className="container hero-foot"><span>SCROLL TO EXPLORE</span><div className="hero-line"/><span>01 — 05</span></div></section>
      <div className="trust-strip"><div className="container trust-inner"><span className="trust-title">{fa ? 'ساخته‌شده برای مجموعهٔ تو' : 'MADE FOR YOUR COLLECTION'}</span>{t.trust.map((item, index) => <div key={item}><span className="trust-icon">{index === 0 ? <Film size={16}/> : index === 1 ? <Sparkles size={16}/> : <Code2 size={16}/>}</span>{item}</div>)}</div></div>
      <section className="section features-section" id="features"><div className="container"><div className="split-heading"><SectionHeading {...t.features}/><p className="heading-aside">{fa ? 'یک جای دنج برای تمام داستان‌هایی که دوست داری.' : 'A little more room for the stories you love.'}</p></div><div className="feature-grid">{t.features.items.map((item, index) => { const Icon = icons[item.id]; return <motion.article className="feature-card" key={item.id} whileHover={reducedMotion ? undefined : { y: -5 }} transition={{ duration: .2 }}><div className="card-top"><span className="feature-icon"><Icon size={20}/></span><span className="card-number">{String(index + 1).padStart(2, '0')}</span></div><h3>{item.title}</h3><p>{item.description}</p></motion.article>; })}</div></div></section>
      <section className="section experience-section" id="experience"><div className="container"><SectionHeading {...t.preview}/><div className="screenshot-gallery">{['home', 'details', 'settings'].map((id, index) => { const item = t.preview.items.find(preview => preview.id === id); return <figure className="screenshot-card" key={id}><div className="screenshot-media"><img className="app-screenshot" src={`${basePath}screenshots/${id}.png`} alt={item.alt} width="1320" height="869" loading="lazy" decoding="async"/></div><figcaption className="screenshot-caption"><span className="screenshot-index">0{index + 1}</span><div><h3>{item.title}</h3><p>{item.description}</p></div></figcaption></figure>; })}</div></div></section>
      <section className="section workflow-section" id="workflow"><div className="container"><SectionHeading {...t.workflow}/><div className="steps">{t.workflow.items.map((item,index)=><article key={item.title}><div className="step-top"><span>0{index + 1}</span><ArrowDownRight size={20}/></div><h3>{item.title}</h3><p>{item.description}</p></article>)}</div></div></section>
      <section className="source-section" id="source"><div className="container"><div className="source-panel"><div className="source-pattern">{'{ }'}</div><div className="source-content"><span className="eyebrow light"><span/> {t.source.eyebrow}</span><h2>{t.source.title}</h2><p>{t.source.description}</p><div className="source-actions"><Button href={repo}><Github size={18}/>{t.source.github}</Button><a href={`${repo}/issues`} className="source-issues">{t.source.issues} <ArrowRight size={16}/></a></div><small>{t.source.licenseNote}</small></div><div className="source-emblem"><Github size={104} strokeWidth={1}/><span>BUILD IN THE OPEN</span></div></div></div></section>
      <section className="section faq-section"><div className="container faq-layout"><SectionHeading {...t.faq}/><div className="faq-list">{t.faq.items.map(item=><details key={item.question}><summary>{item.question}<ChevronDown size={18}/></summary><p>{item.answer}</p></details>)}</div></div></section>
      <section className="final-section"><div className="container final-inner"><span className="eyebrow"><span/> {t.download.eyebrow}</span><h2>{t.download.title}</h2><p>{t.download.description}</p><div className="final-actions"><Button href={download}>{t.download.action}</Button><Button href={repo} secondary>{t.download.source}</Button></div></div></section>
    </main><footer><div className="container footer-main"><div><Wordmark basePath={basePath}/><p>{t.footer.description}</p></div><div className="footer-links"><a href={download}>{fa ? 'دریافت برنامه' : 'Get Filmam'}</a><a href={repo}>{t.footer.source}</a><a href={`${repo}/issues`}>{t.footer.issues}</a></div></div><div className="container footer-bottom"><span>© {new Date().getFullYear()} FILMAM</span><span>MADE FOR THE STORIES YOU KEEP ✳</span></div></footer>
  </div>;
}
