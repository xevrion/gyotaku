// How picture search works, and how well. Every row of the table is what
// gyotaku 0.2.0 returned for that word on the hero's twelve screenshots
// (assets/demo/pictures.ts), the misses included, and the numbers are the
// measured ones in notes.md. Keep both in step with those.

const FOUND = [
  { word: "cat", got: "the cat photo, and the kitten in a chat", ok: true },
  { word: "pizza", got: "the pizza", ok: true },
  { word: "receipt", got: "the invoice email, which never says receipt", ok: true },
  { word: "ticket", got: "the boarding pass", ok: true },
  { word: "puppy", got: "the dog in the park", ok: true },
  { word: "dog", got: "the dog, then the kitten in the chat too", ok: false },
  { word: "terminal", got: "the chat, not the terminal", ok: false },
  { word: "chart", got: "the shopping list (there is no chart)", ok: false },
];

const FACTS = [
  {
    value: "On your CPU",
    label: "It runs OpenAI's CLIP model locally. No GPU, no account, and no picture ever leaves your computer.",
  },
  {
    value: "153 MB, once",
    label: "The model downloads the first time you turn picture search on in settings. Until then it's off.",
  },
  {
    value: "~57 ms",
    label: "per screenshot on an Apple Silicon Mac. Older screenshots are looked at while the computer is idle and plugged in.",
  },
];

export function Pictures() {
  return (
    <section aria-labelledby="pictures" className="w-full">
      <h2 id="pictures" className="font-display text-[2.25rem] leading-[1.08] text-ink sm:text-5xl">
        It looks at the picture too
      </h2>
      <p className="mt-3 max-w-2xl text-lg leading-relaxed text-dim">
        New in 0.2. Type what a screenshot shows and gyotaku finds it, even when
        no text in it says so. Picture matches come after the text ones and are
        marked <span className="text-ink">looks like it</span>, so you always
        know which is which.
      </p>

      <div className="mt-10 grid items-start gap-10 md:grid-cols-[1fr_1.05fr] md:gap-14">
        <dl className="flex flex-col gap-8">
          {FACTS.map((f) => (
            <div key={f.value} className="flex flex-col gap-2">
              <dt className="order-2 max-w-[26rem] leading-snug text-dim">{f.label}</dt>
              <dd className="font-display order-1 text-[1.9rem] leading-none text-ink tabular-nums sm:text-[2.25rem]">
                {f.value}
              </dd>
            </div>
          ))}
        </dl>

        <figure className="overflow-hidden rounded-2xl bg-panel shadow-[var(--shadow)]">
          <figcaption className="flex items-center justify-between gap-3 border-b border-line px-4 py-3 text-[13px] text-dim">
            <span>What it found in the twelve screenshots above</span>
            <span className="shrink-0 font-mono text-[12px] text-faint">gyotaku 0.2.0</span>
          </figcaption>
          <table className="w-full text-[13px] sm:text-[14px]">
            <thead className="sr-only">
              <tr>
                <th scope="col">Typed</th>
                <th scope="col">Found</th>
                <th scope="col">Right?</th>
              </tr>
            </thead>
            <tbody>
              {FOUND.map((f, i) => (
                <tr key={f.word} className={i ? "border-t border-line" : ""}>
                  <td className="py-3 pr-3 pl-4 align-top font-mono text-[12px] whitespace-nowrap text-ink sm:text-[13px]">
                    {f.word}
                  </td>
                  <td className="py-3 pr-3 align-top text-dim">{f.got}</td>
                  <td className={`py-3 pr-4 text-right align-top whitespace-nowrap ${f.ok ? "text-ink" : "text-faint"}`}>
                    {f.ok ? "right" : "off"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </figure>
      </div>

      <p className="mt-10 max-w-2xl leading-relaxed text-dim">
        It knows everyday things well: animals, food, maps, tickets, documents.
        It's weak on fine details and on telling one app window from another
        (it took a chat for a terminal), so when a screenshot has words in it,
        search the words. Those are still found first.
      </p>
    </section>
  );
}
