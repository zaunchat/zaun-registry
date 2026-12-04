// The marketplace categories the registry specification defines, in its order, with a label
// and one line each. A listing names one to three of them.
import type { Category } from '../types';

export const CATEGORIES: readonly { slug: Category; label: string; blurb: string }[] = [
  { slug: 'community', label: 'Community', blurb: 'Welcomes, roles, events and the rest of community life.' },
  { slug: 'developer', label: 'Developer', blurb: 'Tools for developers and bot authors.' },
  { slug: 'fun', label: 'Fun', blurb: 'Jokes, reactions and other things to do together in chat.' },
  { slug: 'games', label: 'Games', blurb: 'Games to play in your channels.' },
  { slug: 'integrations', label: 'Integrations', blurb: 'Bridges to other services.' },
  { slug: 'moderation', label: 'Moderation', blurb: 'Filters, warnings, bans and logs for the people who keep order.' },
  { slug: 'music', label: 'Music', blurb: 'Music and audio in voice channels.' },
  { slug: 'productivity', label: 'Productivity', blurb: 'Reminders, polls, notes and other ways to get things done.' },
  { slug: 'utility', label: 'Utility', blurb: 'Small tools that each do one job.' },
];

/** The label of a category slug. */
export function categoryLabel(slug: Category): string {
  return CATEGORIES.find((c) => c.slug === slug)?.label ?? slug;
}
