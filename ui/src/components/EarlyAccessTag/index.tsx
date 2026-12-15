import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";

/** Marks Flow as an early access product. */
const EarlyAccessTag: React.FC<{ className?: string }> = ({ className }) => {
  const t = useT();
  return (
    <span
      className={cn(
        "flex h-5 shrink-0 items-center rounded bg-green-100 px-1.5 text-xs leading-4 font-medium whitespace-nowrap text-green-800 select-none dark:bg-[#1e5a35] dark:text-[#afffce]",
        className,
      )}>
      {t("Early access")}
    </span>
  );
};

export { EarlyAccessTag };
