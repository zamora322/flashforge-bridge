import React from "react";

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "ghost";
  size?: "sm" | "md" | "lg";
}

export const Button: React.FC<ButtonProps> = ({
  variant = "primary",
  size = "md",
  className = "",
  children,
  disabled,
  ...rest
}) => {
  const base =
    "inline-flex items-center justify-center gap-2 rounded-lg font-medium transition-all duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed focus:outline-none focus-visible:ring-2 focus-visible:ring-[#3b82f6]/60";

  const variants: Record<NonNullable<ButtonProps["variant"]>, string> = {
    primary:
      "bg-gradient-to-b from-[#3b82f6] to-[#2563eb] text-white font-semibold shadow-[0_6px_20px_rgba(59,130,246,0.32)] hover:brightness-110 active:translate-y-[0.5px]",
    secondary:
      "bg-[#171a22] text-[#f1f5f9] border border-[#252a36] hover:border-[#3b82f6]/60 hover:bg-[#1f2430]",
    ghost:
      "bg-transparent text-[#94a3b8] hover:text-[#f1f5f9] hover:bg-[#171a22]/80",
  };

  const sizes: Record<NonNullable<ButtonProps["size"]>, string> = {
    sm: "px-3 py-1.5 text-xs",
    md: "px-4 py-2.5 text-sm",
    lg: "px-6 py-3 text-base",
  };

  return (
    <button
      className={`${base} ${variants[variant]} ${sizes[size]} ${className}`}
      disabled={disabled}
      {...rest}
    >
      {children}
    </button>
  );
};
