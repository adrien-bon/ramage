# Chaînes de l'interface. Le balisage utilise des crochets ; { } appartient à Fluent.

iron-price = Le prix du [term=iron_price]fer[/term] monte[icon=iron/] de [b][gold]+{ $pct } %[/gold][/b].
iron-price-breakdown = Demande militaire [green]+{ $military } %[/green], [term=road_danger]routes dangereuses[/term] [red]+{ $roads } %[/red].
    .tooltip = [b]Fer[/b] : utilisé par les forgerons et les armées.
stock = { $count ->
    [one] Il reste [b]une[/b] caisse de [icon=wheat/]blé.
   *[other] Il reste [b]{ $count }[/b] caisses de [icon=wheat/]blé.
}
greeting = Bienvenue, { $name } ! Votre bourse contient [icon=gold/] [b]{ $gold }[/b].
