import { stepArticles } from "../content.ts";

export function visualGuide(id: string) {
  switch (id) {
    case stepArticles[1]:
      return "channels";
    case stepArticles[2]:
      return "crop";
    case stepArticles[3]:
      return "gradient";
    case stepArticles[6]:
    case "reduire-le-bruit":
      return "noise";
    case stepArticles[7]:
      return "stretch";
    case stepArticles[9]:
      return "boost";
  }
}
export type ComparisonGuide = Exclude<ReturnType<typeof visualGuide>, "noise" | "crop" | undefined>;

// Le bord droit est compté depuis la gauche, la coupe depuis la droite.
export const examples = [
  { name: "NGC 6960", frames: 53, proposed: 93, starX: 207, starY: 89 },
  { name: "NGC 7000", frames: 163, proposed: 60, starX: 241, starY: 112 },
];

export function cropReading(example: (typeof examples)[number], edge: number) {
  const cut = 320 - edge;
  const distance = edge - 1 - example.starX;
  const state =
    cut < example.proposed - 2
      ? "gray"
      : cut < example.proposed
        ? "safety"
        : distance < 0
          ? "lost"
          : distance < 6
            ? "halo"
            : "safe";
  return { cut, distance, state } as const;
}
