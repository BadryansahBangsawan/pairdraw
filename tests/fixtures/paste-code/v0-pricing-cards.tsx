import { Check } from "lucide-react"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"

type Plan = {
  name: string
  price: number
  description: string
  features: string[]
  highlighted?: boolean
}

const plans: Plan[] = [
  {
    name: "Starter",
    price: 0,
    description: "For side projects",
    features: ["3 projects", "Community support"],
  },
  {
    name: "Pro",
    price: 20,
    description: "For working designers",
    features: ["Unlimited projects", "Agent runs", "Priority support"],
    highlighted: true,
  },
]

const formatPrice = (price: number) => (price === 0 ? "Free" : `$${price}/mo`)

export function PricingCards({ plans }: { plans: Plan[] }) {
  return (
    <section className="grid gap-6 md:grid-cols-2 lg:grid-cols-3">
      {plans.map((plan) => (
        <Card
          key={plan.name}
          className={cn(
            "relative flex flex-col justify-between rounded-xl border bg-card p-6 shadow-sm",
            plan.highlighted && "ring-2 ring-primary"
          )}
        >
          <CardHeader className="p-0">
            <CardTitle className="text-lg font-semibold">{plan.name}</CardTitle>
            <CardDescription>{plan.description}</CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-4 p-0 pt-6">
            <p className="text-3xl font-bold tracking-tight">{formatPrice(plan.price)}</p>
            <ul className="flex flex-col gap-2 text-sm text-muted-foreground">
              {plan.features.map((feature) => (
                <li key={feature} className="flex items-center gap-2">
                  <Check className="size-4 text-primary" />
                  {feature}
                </li>
              ))}
            </ul>
            <Button className="mt-2 w-full" variant={plan.highlighted ? "default" : "outline"}>
              {plan.price === 0 ? "Start free" : "Upgrade"}
            </Button>
          </CardContent>
        </Card>
      ))}
    </section>
  )
}

export default function Page() {
  const { plans: pagePlans } = usePlans()
  return <PricingCards plans={pagePlans} />
}
