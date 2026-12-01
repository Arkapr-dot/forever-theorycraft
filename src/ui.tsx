import {
  useLayoutEffect,
  useRef,
  type ButtonHTMLAttributes,
  type ReactNode,
} from "react";

const paths = {
  sheet: "M5 3h10l4 4v14H5z M14 3v5h5 M8 12h8 M8 16h6",
  theory: "M3 19h18 M5 15l4-5 4 2 6-7 M15 5h4v4",
  fantasy: "m12 3 2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5z",
  gear: "m4 18 10-10 M13 4a5 5 0 0 0 6 6l-3 3a5 5 0 0 1-5-1 M4 17l3 3",
  raid: "M12 3 4 6v6c0 4 3 7 8 9 5-2 8-5 8-9V6z M12 7v9",
  lock: "M7 10h10v9H7z M9 10V7a3 3 0 0 1 6 0v3",
  plus: "M12 5v14 M5 12h14",
  arrow: "M4 12h15 M13 6l6 6-6 6",
  back: "M20 12H5 M11 6l-6 6 6 6",
  copy: "M8 8h12v13H8z M5 16H3V3h12v2",
  trash: "M4 7h16 M9 7V4h6v3 M7 7l1 13h8l1-13 M10 10v7 M14 10v7",
  user: "M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0 M4 20a8 7 0 0 1 16 0",
  library: "M3 5h4v14H3z M9 5h4v14H9z M15 6l4-1 3 13-4 1z",
  drive: "m4 7 2-3h12l2 3 2 10H2z M3 13h18 M16 15h2",
  check: "m5 12 4 4L19 6",
  close: "m6 6 12 12 M18 6 6 18",
  chevron: "m9 5 7 7-7 7",
  pen: "m5 16 11-11 3 3L8 19l-4 1z M14 7l3 3",
} as const;
export type IconName = keyof typeof paths;
export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.55"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  );
}
export function Button({
  icon,
  children,
  tone = "plain",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  icon?: IconName;
  tone?: "plain" | "gold" | "danger";
  children?: ReactNode;
}) {
  return (
    <button type="button" className={"btn " + tone} {...props}>
      {icon && <Icon name={icon} size={16} />}
      {children}
    </button>
  );
}
export interface Prompt {
  title: string;
  opener?: HTMLElement;
  body: string;
  confirm: string;
  action: () => void;
}
export function Confirm({
  prompt,
  cancel,
}: {
  prompt: Prompt;
  cancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const el = dialog.current!;
    const opener = prompt.opener ?? document.activeElement;
    el.showModal();
    return () => {
      el.close();
      if (opener instanceof HTMLElement && opener.isConnected) {
        opener.focus({ preventScroll: true });
      }
    };
  }, [prompt]);
  return (
    <dialog
      ref={dialog}
      aria-labelledby="confirm-title"
      onCancel={(e) => {
        e.preventDefault();
        cancel();
      }}
    >
      <h2 id="confirm-title">{prompt.title}</h2>
      <p>{prompt.body}</p>
      <div className="actions">
        <Button autoFocus onClick={cancel}>
          Keep working
        </Button>
        <Button tone="danger" onClick={prompt.action}>
          {prompt.confirm}
        </Button>
      </div>
    </dialog>
  );
}
