// Evaluated at build time and in tests only. No runtime discovery or user Pi config.
import providers from './providers.json' with { type: 'json' }

export const catalogs = {}
for (const {id, first} of providers) {
  if (id === 'offline') continue
  const module = await import('@earendil-works/pi-ai/providers/'+id+'.models')
  const models = Object.values(module[id.toUpperCase().replaceAll('-', '_')+'_MODELS'])
    .filter(m => m.input.includes('text') && !m.id.includes('contributor') &&
      !/deep-research|robotics|customtools/.test(m.id) &&
      ['openai-completions','openai-responses','anthropic-messages','google-generative-ai'].includes(m.api))
    .sort((a,b) => Number(b.id === first) - Number(a.id === first))
  if (!models.length || models.some(m => m.provider !== id || !m.baseUrl.startsWith('https://') || m.baseUrl.includes('{'))) {
    throw Error('Invalid Pi provider: '+id)
  }
  catalogs[id] = Object.fromEntries(models.map(m => [m.id, m]))
}
