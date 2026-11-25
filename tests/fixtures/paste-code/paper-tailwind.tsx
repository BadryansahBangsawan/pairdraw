export default function HeroFrame() {
  return (
    <div className="relative flex h-[640px] w-[1024px] flex-col items-start justify-start gap-8 overflow-hidden bg-[#FFFFFF] px-16 py-24">
      <div className="flex flex-row items-center justify-start gap-3 rounded-full border border-[#E5E5E5] bg-[#FAFAFA] px-4 py-2">
        <div className="h-2 w-2 rounded-full bg-[#22C55E]" />
        <span className="text-[13px] font-medium leading-[16px] text-[#404040]">
          v0.20 is out
        </span>
      </div>
      <h1 className="w-[720px] text-[56px] font-semibold leading-[64px] tracking-[-1.5px] text-[#0A0A0A]">
        Design that ships as code
      </h1>
      <p className="w-[560px] text-[18px] leading-[28px] text-[#525252]">
        Paste React, Tailwind or HTML and keep editing it as layers.
      </p>
      <div className="flex flex-row items-center justify-start gap-4">
        <div className="flex h-12 w-40 items-center justify-center rounded-[10px] bg-[#4F46E5]">
          <span className="text-[15px] font-medium text-[#FFFFFF]">Start designing</span>
        </div>
        <div className="flex h-12 w-32 items-center justify-center rounded-[10px] border border-[#D4D4D4] bg-transparent">
          <span className="text-[15px] font-medium text-[#0A0A0A]">Docs</span>
        </div>
      </div>
      <div className="absolute bottom-8 right-8 h-[120px] w-[160px] rounded-[16px] bg-[#F5F5F5]" />
    </div>
  )
}
