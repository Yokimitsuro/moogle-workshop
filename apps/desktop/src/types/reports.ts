/** What is sent when the player reports a problem. */
export interface Report {
  /** The same one when it is sent again, so that there is only one issue. */
  id: string;
  text: string;
  game: string | null;
  version: string;
  system: string;
  language: string;
  /** JPEG, in base64. */
  pictures: string[];
}
