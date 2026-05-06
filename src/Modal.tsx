import { useEffect, useRef, type FormEventHandler, type MouseEvent, type KeyboardEvent, type ReactNode } from 'react';

type ModalProps = {
  children: ReactNode;
  isOpen: boolean;
  onClose: () => void;
  onSubmit?: FormEventHandler<HTMLFormElement>;
  titleId: string;
};

function Modal({ children, isOpen, onClose, onSubmit, titleId }: ModalProps) {
  const dialogRef = useRef<HTMLDivElement | HTMLFormElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const setDialogRef = (node: HTMLDivElement | HTMLFormElement | null) => {
    dialogRef.current = node;
  };

  useEffect(() => {
    if (!isOpen) {
      return;
    }

    previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const focusTarget = dialogRef.current?.querySelector<HTMLElement>(
      'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
    );
    focusTarget?.focus();

    return () => {
      previousFocusRef.current?.focus();
    };
  }, [isOpen]);

  if (!isOpen) {
    return null;
  }

  const dialogProps = {
    'aria-labelledby': titleId,
    'aria-modal': true,
    className: 'modal-card',
    onMouseDown: (event: MouseEvent<HTMLDivElement | HTMLFormElement>) => event.stopPropagation(),
    onKeyDown: (event: KeyboardEvent<HTMLDivElement | HTMLFormElement>) => {
      if (event.key === 'Escape') {
        onClose();
      }
    },
    ref: setDialogRef,
    role: 'dialog',
    tabIndex: -1,
  } as const;

  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      {onSubmit ? (
        <form {...dialogProps} onSubmit={onSubmit}>
          {children}
        </form>
      ) : (
        <div {...dialogProps}>{children}</div>
      )}
    </div>
  );
}

export default Modal;
