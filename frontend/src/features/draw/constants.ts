/** Logical size of the board. Every client draws on the same area, whatever size the canvas has on screen. */
export const BOARD_WIDTH = 1600;
export const BOARD_HEIGHT = 1000;

export const MIN_BRUSH = 1;
export const MAX_BRUSH = 255;

/** How often the points collected since the last batch go out as a draft packet. */
export const DRAFT_BATCH_MS = 35;
