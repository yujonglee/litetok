export const zone = 'stopdividingbyfour.com';
export const domain = `registry.${zone}`;
export const snapshotPath = '/v1';
export const snapshotContract = {
  schema_major: 1,
  request_rule: 'provider-events-v2-cohere',
  media_rule: 'media-v2-cohere',
  tokenizerFamilies: ['bpe', 'unigram', 'unknown', 'wordlevel', 'wordpiece'],
  framing: {
    fields: ['per_message', 'per_name', 'reply', 'system', 'tools'],
    tools: [
      'choice_any',
      'choice_tool',
      'parallel_call',
      'parallel_turn',
      'per_input',
      'present',
      'present_serial',
      'single_call',
    ],
  },
  images: [
    'anthropic_patch',
    'aspect_tile',
    'best_fit_tile',
    'budget_grid',
    'cohere_tile',
    'cohere_vision',
    'deep_seek_v41',
    'fixed',
    'gemini_crop',
    'gemini_tile',
    'inkling',
    'liquid_tile',
    'moon_vit',
    'nemotron_grid',
    'open_ai_tile',
    'patch',
    'phi4_tile',
    'pixel_area',
    'smart_resize',
  ],
  audio: ['linear_rate'],
};
