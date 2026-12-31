import { readFile } from 'node:fs/promises';

/** The folder that build.sh made. */
export const built = new URL('../../results/trainer/', import.meta.url);

export const read = (path) => readFile(new URL(path, built));

export const turnStart = (scores) => ({
  scores, current: 0, turn_points: 0, dice: 6, roll: null, offer: null,
});
