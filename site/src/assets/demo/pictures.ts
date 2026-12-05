// The hero demo's picture side: four screenshots that are mostly a picture,
// and what gyotaku 0.2.0 itself found when asked for each word below across
// all twelve demo screenshots (`gyotaku search <word>` with picture search
// on, keeping the results it marks "looks like it"). The demo never guesses:
// a word that isn't here finds no pictures, and the misses are kept as they
// came out ("terminal" brings up the chat, not the terminal).
//
// Photos are CC0, from Wikimedia Commons: "Domestic shorthair cat portrait in
// grass", "Gun dog running on grass", "Pizza 15" and "Kitten sleeping".
import type { StaticImageData } from "next/image";
import cat from "./pictures/cat.jpg";
import chat from "./pictures/chat.jpg";
import dog from "./pictures/dog.jpg";
import pizza from "./pictures/pizza.jpg";

export type DemoShot = {
  id: string;
  name: string;
  image: StaticImageData;
  lines: { x: number; y: number; w: number; h: number; score: number; text: string }[];
};

// The lines are what `gyotaku ocr --boxes` read in each, like the other eight.
export const PICTURE_SHOTS: DemoShot[] = [
  { id: "cat", name: "a photo of a cat", image: cat, lines: [] },
  {
    id: "pizza",
    name: "a photo of a dessert pizza",
    image: pizza,
    lines: [{ x: 0.024, y: 0.098, w: 0.046, h: 0.031, score: 0.9, text: "SETE" }],
  },
  {
    id: "chat",
    name: "a chat with a photo of a sleeping kitten",
    image: chat,
    lines: [
      { x: 0.449, y: 0.047, w: 0.102, h: 0.063, score: 1, text: "Maya" },
      { x: 0.062, y: 0.198, w: 0.649, h: 0.057, score: 1, text: "look who fell asleep on my keyboard again" },
      { x: 0.51, y: 0.803, w: 0.424, h: 0.051, score: 1, text: "not moving for 3 hours then" },
    ],
  },
  {
    id: "dog",
    name: "a photo of a dog in a park",
    image: dog,
    lines: [{ x: 0.748, y: 0.861, w: 0.202, h: 0.06, score: 1, text: "04.04.2015" }],
  },
];

// Word to the ids of the screenshots found by what they show, best first.
export const LOOKS_LIKE: Record<string, string[]> = {
  cat: ["chat", "cat"],
  cats: ["chat"],
  "a cat": ["chat", "cat"],
  kitten: ["chat", "cat"],
  kitty: ["chat", "cat"],
  dog: ["dog", "chat"],
  dogs: ["chat", "dog"],
  "a dog": ["dog", "chat"],
  puppy: ["dog"],
  animal: ["chat", "dog"],
  animals: ["chat", "dog"],
  pet: ["chat"],
  pets: ["chat"],
  pizza: ["pizza"],
  food: ["notes", "pizza"],
  dessert: ["pizza", "notes"],
  strawberry: ["pizza"],
  strawberries: ["pizza"],
  chocolate: ["pizza"],
  banana: ["pizza", "notes"],
  plate: ["pizza"],
  leash: ["chat"],
  fur: ["chat", "dog"],
  paws: ["chat"],
  sleeping: ["chat"],
  cute: ["chat"],
  map: ["map"],
  chart: ["notes"],
  receipt: ["invoice"],
  code: ["terminal", "chat"],
  terminal: ["chat"],
  spreadsheet: ["sheet", "chat"],
  notes: ["notes"],
  ticket: ["boarding"],
  wifi: ["wifi"],
  phone: ["chat"],
  chat: ["chat", "notes"],
  message: ["chat"],
};
