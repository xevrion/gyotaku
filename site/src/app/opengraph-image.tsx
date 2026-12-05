import { OG_SIZE, ogCard } from "@/lib/og-card";

export const alt =
  "gyotaku: Ctrl F for your screenshots, now by what's in the picture too. The search window on Hokusai's Great Wave, with a search for cat finding a photo of a cat.";
export const size = OG_SIZE;
export const contentType = "image/png";

export default function Image() {
  return ogCard(["Now by what's in the picture too.", "Free, open source, fully offline."], true);
}
