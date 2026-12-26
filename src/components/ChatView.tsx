import { useRef, useState, type FormEvent, type KeyboardEvent } from "react";

import { useI18n } from "../i18n";

type ChatMessage =
  | { id: number; role: "user"; text: string }
  | { id: number; role: "assistant"; kind: "welcome" | "localReply" };

const INITIAL_MESSAGES: ChatMessage[] = [
  { id: 1, role: "assistant", kind: "welcome" },
];

export function ChatView({
  onOpenTutor,
  onOpenPractice,
}: {
  onOpenTutor?: () => void;
  onOpenPractice?: () => void;
}) {
  const { t } = useI18n();
  const [messages, setMessages] = useState<ChatMessage[]>(INITIAL_MESSAGES);
  const [draft, setDraft] = useState("");
  const nextIdRef = useRef(2);
  const composerRef = useRef<HTMLTextAreaElement | null>(null);

  const submitMessage = () => {
    const text = draft.trim();
    if (text.length === 0) {
      return;
    }
    const userId = nextIdRef.current;
    const replyId = userId + 1;
    nextIdRef.current = replyId + 1;
    setMessages((current) => [
      ...current,
      { id: userId, role: "user", text },
      { id: replyId, role: "assistant", kind: "localReply" },
    ]);
    setDraft("");
    composerRef.current?.focus();
  };

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    submitMessage();
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      submitMessage();
    }
  };

  return (
    <section className="view chat-view" aria-labelledby="chat-heading">
      <header className="chat-header">
        <p className="eyebrow">{t("chatEyebrow")}</p>
        <h2 id="chat-heading">{t("chatHeading")}</h2>
        <p className="lede">{t("chatLede")}</p>
      </header>

      <div
        className="chat-conversation"
        role="log"
        aria-label={t("chatConversationLabel")}
        aria-live="polite"
        aria-relevant="additions"
      >
        {messages.map((message) => {
          if (message.role === "user") {
            return (
              <article
                key={message.id}
                className="chat-message chat-message--user"
                aria-label={t("chatYou")}
              >
                <p>{message.text}</p>
              </article>
            );
          }
          if (message.kind === "welcome") {
            return (
              <article
                key={message.id}
                className="chat-message chat-message--assistant chat-welcome"
              >
                <span className="chat-welcome__mark" aria-hidden="true">
                  ∑
                </span>
                <div className="chat-welcome__content">
                  <h3>{t("chatWelcomeTitle")}</h3>
                  <p>{t("chatWelcomeBody")}</p>
                  <div className="practice-actions">
                    <button
                      type="button"
                      className="button"
                      onClick={() => onOpenTutor?.()}
                    >
                      {t("chatOpenTutor")}
                    </button>
                    <button
                      type="button"
                      className="button"
                      onClick={() => onOpenPractice?.()}
                    >
                      {t("chatOpenPractice")}
                    </button>
                  </div>
                </div>
              </article>
            );
          }
          return (
            <article
              key={message.id}
              className="chat-message chat-message--assistant"
              aria-label="AI Math Tutor"
            >
              <span className="chat-message__mark" aria-hidden="true">
                ∑
              </span>
              <p>{t("chatLocalReply")}</p>
            </article>
          );
        })}
      </div>

      <div className="chat-composer-area">
        <div className="chat-m6-note" role="note">
          <span className="badge">M6</span>
          <p>{t("chatM6Note")}</p>
        </div>
        <form className="chat-composer" onSubmit={handleSubmit}>
          <label className="visually-hidden" htmlFor="chat-composer">
            {t("chatComposerLabel")}
          </label>
          <textarea
            id="chat-composer"
            ref={composerRef}
            rows={3}
            value={draft}
            placeholder={t("chatComposerPlaceholder")}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={handleKeyDown}
          />
          <div className="chat-composer__footer">
            <span className="chat-composer__hint">{t("chatComposerHint")}</span>
            <button
              type="submit"
              className="button button--primary"
              disabled={draft.trim().length === 0}
            >
              {t("chatSend")}
            </button>
          </div>
        </form>
      </div>
    </section>
  );
}
