//! Program in the normalized semantic model.
use super::*;

/// An ordered instruction stream. Each `Effect` publishes its own typed
/// receipt before the next instruction; `Group` nests that same stream without
/// adding a receipt. Operations nested inside one effect do not gain independent
/// result IDs. Keep continuous changes from one instruction in one payload.
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct Program {
    pub instructions: Vec<Instruction>,
}

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
#[serde(tag = "kind", content = "args")]
pub enum Instruction {
    /// One operation and its typed receipt. Record only what the operation's
    /// result contract provides: a choice, observation, payment, created set,
    /// movement transition, or another stated result, not a generic object list.
    Effect {
        result: ResultId,
        operation: Operation,
    },
    /// A sequence in the current instruction/receipt scope. Child instructions
    /// keep their own receipts; this wrapper is neither a batch nor a new result.
    Group(Program),
    /// Execute one branch in its own cloned lexical scope. Branch-local results
    /// do not become ordinary outer references; use `JoinResults` for an explicit
    /// alternative receipt. Both branches can reuse a declaration spelling.
    If {
        condition: Condition,
        then: Program,
        otherwise: Program,
    },
    /// Ask `decider` whether to run the body. Native receipt exports retain its
    /// object selections, creations and transitions, including an empty outcome
    /// when declined. Other local results and branch receipt groups stay private.
    Optional { decider: PlayerRef, body: Program },
    /// Run `body`, then run it again if it reached `RepeatProcess`. Multiple
    /// requests in one run still schedule only one next run.
    /// Immediate body choices/results are gathered; private nested choice groups
    /// do not escape. This is a repeatable process, not a fixed-count action.
    Repeatable(Program),
    /// Each player, as `binding`, does `body`: choices in APNAP order, and the
    /// actions then happen together (101.4). A `ChooseOne` with one action per
    /// option is one phase: each player chooses a legal option and its objects,
    /// then the chosen actions happen together even across different options.
    /// A subsequent `JoinResults` collects the chosen action's receipt from
    /// each player without adding an event. A choice made in `body` can be read
    /// after the loop as a set of every player's picks. An immediate observation
    /// exports the union of the observed cards. Each player's contribution
    /// preserves its original card incarnations and order. Empty observations
    /// add no cards and the union carries no cross-player order. A single
    /// `Operation::Together` in the body joins every player's actions in the
    /// same simultaneous phase. The binding stays local to the body.
    ForEachPlayer {
        players: PlayerSet,
        binding: LoopBinding,
        /// Turn order begins with this player instead of the active player.
        starting_with: Option<PlayerRef>,
        /// Proceeds in the direction chosen earlier, not in turn order.
        in_chosen_direction: bool,
        body: Program,
    },
    /// The decider picks one option as this resolves; no target is announced.
    /// With `offered`, the game first picks that many options at random and the
    /// decider picks among those, as Forge's `GenericChoice | NumRandomChoices$`.
    /// Options have independent lexical scopes. Only an explicit `JoinResults`
    /// exposes alternative receipts outside the selected option.
    ChooseOne {
        decider: PlayerRef,
        options: Vec<Program>,
        offered: Option<Expr>,
    },
    /// Run `body`, and run it again each time it reached `RepeatProcess`, for
    /// at most this many runs in all: "repeat this process X more times".
    /// Results remain local; unlike `Repeatable`, this form exports no receipts.
    /// `amount` is a total-run cap, not an unconditional iteration count.
    RepeatableWithLimit { amount: Expr, body: Program },
    /// Run `body` once for each of these objects, read as `ObjectRef::Bound`.
    /// The objects are fixed as the loop begins; a later change to the set adds
    /// or removes no runs. The binding stays local; immediate body results are
    /// gathered for later reads. This does not turn separate child instructions
    /// into one batch.
    ///
    /// The set has no order of its own (101.4, 101.4c). Runs whose first choice
    /// or payment is a player's are grouped by that player in APNAP order, and
    /// each player picks the order of their own runs. Runs that ask nobody run
    /// in an order this ability's controller picks.
    ForEachObject {
        objects: ObjectSet,
        binding: LoopBinding,
        body: Program,
    },
    /// Visit these players once in turn order, starting with the stated player
    /// or at the active player if it is omitted. Each remaining participant
    /// completes their body before the next participant makes any choice.
    /// The binding and receipts stay local to that player's run.
    ForEachPlayerInTurnOrder {
        players: PlayerSet,
        binding: LoopBinding,
        starting_with: Option<PlayerRef>,
        body: Program,
    },
    /// Visit each eligible player once, in the order selected by `chooser`.
    /// Each visit finishes before the next one begins. The player binding and
    /// receipts made within a visit are local to that visit.
    ForEachPlayerInChosenOrder {
        players: PlayerSet,
        binding: LoopBinding,
        chooser: PlayerRef,
        body: Program,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
#[serde(tag = "kind", content = "args")]
pub enum Operation {
    /// Create a once-only delayed trigger (603.7), eligible only after this
    /// instruction has executed. The turn players and start gate are resolved
    /// at creation. A stated expiration cancels a still-waiting trigger; it
    /// does not cancel an ability already on the stack.
    ///
    /// `body` is a lexical closure over the creator's reference frame: targets,
    /// results, payment histories, announced X, event data, bound players, and exact object
    /// incarnations survive independently of the creator's resolution. Source
    /// and ability controller are retained under 603.7d-g. Queries/properties
    /// and arithmetic in the body are evaluated when it resolves, using LKI
    /// where required; capturing references does not snapshot all expressions.
    /// An object that leaves its expected zone and returns is a new object.
    ///
    /// A matcher's own bindings do NOT replace the captured creator's event
    /// bindings: this form has no new targets/modes and exposes no bindings
    /// from the future event.
    /// Body-local results never escape into the creating program.
    CreateDelayedTrigger {
        event: Box<EventSpec>,
        start: DelayedStart,
        expires: Option<Duration>,
        intervening_if: Option<Condition>,
        body: Program,
    },
    /// Privately inspect the queried current objects, retaining their original
    /// identities and order as an observation result. Does not move cards,
    /// reveal them publicly, search, scry, or inspect later top cards anew.
    LookAt {
        player: PlayerRef,
        objects: ObjectSet,
    },
    /// At resolution, create one next-destruction replacement shield per
    /// selected permanent, expiring at end of turn (701.19a). This instruction
    /// does not itself tap, clear damage, remove combat participation, or
    /// regenerate anything. Those happen only when a shield replaces an actual
    /// destruction, unless regeneration is prohibited. Sacrifice/toughness-zero
    /// deaths are not destruction. Each selection is a snapshot of its current
    /// incarnation, and repeated instructions create independent shields.
    CreateRegenerationShields {
        objects: ObjectSet,
    },
    /// One search episode (CR 701.23h), even with several find clauses. Choices
    /// have disjoint original-library identities. A denied/replaced search can
    /// return searched=false; it does not cancel subsequent unconditional work.
    Search {
        searcher: PlayerRef,
        library_owner: PlayerRef,
        top: Option<Expr>,
        choices: Vec<SearchChoice>,
        /// Zones searched besides the library, all of them that player's.
        also: Vec<EventZone>,
        /// "and/or": the searcher chooses which zones to look through.
        either: bool,
        /// Also among the cards the searcher owns outside the game (CR 400.11).
        outside: bool,
    },
    /// Explicit public revelation; searching never implies revelation.
    Reveal {
        objects: ObjectSet,
    },
    /// Reveal from the top of `library` until `count` cards match `filter`, the
    /// optional reveal cap is reached, or the library runs out. The observation
    /// preserves the revealed cards in order, including any matching cards.
    RevealUntil {
        library: PlayerRef,
        filter: ObjectFilter,
        /// How many matching cards end the reveal.
        count: Expr,
        /// The most cards revealed, whichever comes first.
        at_most: Option<Expr>,
    },
    /// Reordering is within each library, without zone changes. Exclusions hold
    /// selected cards out of the shuffle while they remain in that library.
    Shuffle {
        players: PlayerSet,
        excluding: Option<ObjectSet>,
    },
    /// Reposition only cards still in this library, without a zone change.
    /// Reordered revealed/looked-at cards stop being observed and become new
    /// objects (701.20d-e); old observation/selection identities do not follow.
    /// Remember these objects as they are now, for a later "those".
    NoteObjects {
        objects: ObjectSet,
    },
    ReorderLibrary {
        chooser: PlayerRef,
        library_owner: PlayerRef,
        objects: ObjectSet,
        end: SequenceEnd,
        order: CardOrder,
    },
    /// CR 701.22: privately look at N top cards, partition/reorder top and bottom.
    /// Scry 0 emits no scry event. Multiple players decide in APNAP order and
    /// reposition simultaneously; completion triggers follow the whole process.
    Scry {
        players: PlayerSet,
        amount: Expr,
    },
    /// CR 701.25: privately look at N top cards, move any number to the graveyard,
    /// and reorder the rest on top. Surveil 0 emits no surveil event. Its result
    /// keeps the top count and the actual zone transitions for cards moved from
    /// the library, including a replacement destination.
    Surveil {
        players: PlayerSet,
        amount: Expr,
    },
    /// Change one spell on the stack, or the next spell a player casts.
    ChangeSpell {
        subject: SpellSubject,
        changes: Vec<Change>,
    },
    /// Cast or play cards while resolving. The receipt identifies the cards
    /// played and their new incarnations.
    PlayCards {
        actor: PlayerSet,
        action: CardPlayAction,
        cards: ObjectSet,
        count: Count,
        terms: Box<PlayTerms>,
        group: Option<Box<Operand>>,
    },
    /// Copy cards where they are; `ObjectSet::Copies` reads the copies.
    CopyCards {
        actor: PlayerSet,
        objects: ObjectSet,
        times: Expr,
    },
    /// Countering is a rules action; the destination applies only if it succeeds.
    Counter {
        objects: ObjectSet,
        destination: MovementDestination,
        /// Selects this destination only for matching objects; nonmatches are
        /// still countered to their owner's graveyard. None applies it to all.
        destination_when: Option<ObjectFilter>,
    },
    /// Create a triggered ability that lasts for `duration`. Unlike a delayed
    /// trigger it can fire repeatedly, and it announces its own targets.
    CreateTrigger {
        event: Box<EventSpec>,
        duration: Duration,
        announcement: Announcement,
        body: Program,
        /// Ends once it has triggered, as for "your next spell this turn".
        once: bool,
        intervening_if: Option<Condition>,
    },
    /// Repeat the nearest enclosing `Instruction::Repeatable` or `RepeatableWithLimit`.
    RepeatProcess,
    SetLifeTotal {
        players: PlayerSet,
        amount: Expr,
    },
    /// Discard these cards: chosen by whoever the effect says, not by their owner.
    DiscardObjects {
        objects: ObjectSet,
    },
    /// Name a number for later instructions; see `Expr::BoundValue`.
    BindValue {
        value: Expr,
    },
    /// A reflexive trigger (603.12): once, if `performed` happened during this
    /// resolution, it goes on the stack and announces its own targets. `condition`
    /// is checked as it triggers. `body` closes over the creator like a delayed
    /// trigger. No `performed` means reaching this instruction is the event, as
    /// Forge's `ImmediateTrigger`: an `If` around it says when.
    ReflexiveTrigger {
        performed: Option<ResultId>,
        condition: Option<Condition>,
        announcement: Announcement,
        body: Program,
    },
    /// Return these moved objects to where they were when `duration` ends, in one
    /// effect with the move (610.3). If `duration` has already ended, the move
    /// does not happen.
    ReturnAfter {
        objects: ObjectSet,
        duration: Duration,
    },
    /// Create a replacement effect on future events (CR 614.1, 615). Unlike a
    /// delayed trigger, `body` changes the pending event as it would happen.
    CreateReplacement {
        event: ReplacementEvent,
        limit: ReplacementLimit,
        duration: Duration,
        body: Program,
    },
    /// Apply a change to the currently proposed event. Legal only inside a
    /// replacement program for an event supporting this change.
    ModifyEvent {
        change: EventChange,
    },
    /// A resolution-time cost, with a typed decision/result. This differs from
    /// announcement costs on an activated ability.
    PayCost {
        player: PlayerRef,
        cost: Cost,
        optional: bool,
    },
    RemoveCounters {
        removals: Vec<CounterRemoval>,
    },
    /// Attach the legal members of the set to this host. A successful receipt
    /// records actual new attachments. An illegal or unchanged attachment does
    /// not trigger a reflexive follow-up that reads this operation's result.
    Attach {
        attachments: ObjectSet,
        host: ObjectRef,
    },
    /// Every definition in this instruction is created in one batch. Counts and
    /// initial copiable values are evaluated before any token enters. Ability
    /// definitions, including characteristic-defining recipes, remain live.
    CreateTokens {
        players: PlayerSet,
        tokens: Vec<TokenSpec>,
        entry: BattlefieldArrival,
    },
    /// Resolution-time choice. Its result is the selected current objects;
    /// it does not announce targets or mutate the selected objects.
    ChooseObjects {
        player: PlayerRef,
        objects: ObjectSet,
        count: Count,
        constraints: Vec<SelectionConstraint>,
    },
    /// Its transition receipt contains the cards actually drawn, excluding
    /// cards moved to hand by an action that replaced the draw.
    Draw {
        players: PlayerSet,
        amount: Expr,
    },
    /// Players choose their cards before the simultaneous discard batch.
    Discard {
        players: PlayerSet,
        amount: Expr,
        random: bool,
    },
    GainLife {
        players: PlayerSet,
        amount: Expr,
    },
    LoseLife {
        players: PlayerSet,
        amount: Expr,
    },
    Mill {
        players: PlayerSet,
        amount: Expr,
    },
    AddMana {
        players: PlayerSet,
        mana: ManaProduction,
        restriction: Option<ManaUse>,
    },
    /// Damage from one source. The first part is required and all parts
    /// deal damage simultaneously.
    DealDamage {
        source: ObjectRef,
        recipients: Recipients,
        amount: Expr,
        rider: Option<DamageRider>,
        additional: Vec<DamagePart>,
        preventable: bool,
    },
    /// Each object deals damage at the same time; `ObjectRef::Affected` reads
    /// that object in `recipients` and `amount`.
    DealDamageFromEach {
        sources: ObjectSet,
        recipients: Recipients,
        amount: Expr,
    },
    Destroy {
        objects: ObjectSet,
        regeneration: bool,
    },
    Move {
        objects: ObjectSet,
        destination: MovementDestination,
        /// Qualifications on the moved set never introduce a subset choice.
        qualifiers: Vec<SelectionConstraint>,
    },
    SetTapped {
        objects: ObjectSet,
        tapped: bool,
    },
    /// Each player chooses their own eligible permanents in APNAP order;
    /// selections are collected before one simultaneous sacrifice batch.
    Sacrifice {
        players: PlayerSet,
        objects: ObjectSet,
        choose: Option<Count>,
    },
    /// All choices precede one simultaneous placement event batch.
    PutCounters {
        placements: Vec<CounterPlacement>,
    },
    CreateContinuousEffect {
        source: ObjectRef,
        affected: EffectSubjects,
        changes: Vec<Change>,
        duration: Duration,
        evaluation: EffectEvaluation,
    },
    /// One rules-defined action with no decomposition, from a reviewed row in
    /// `rewrites/primitives.json5`. Unlike `Named`, its operands are bound in the
    /// enclosing scope and none is left unreduced. Counts as complete, and reports
    /// list the records that depend on one.
    Primitive {
        actor: PlayerSet,
        name: String,
        operands: Vec<Operand>,
    },
    /// An action with no reduced form, carried out by `actor`. Never present on
    /// a complete card. It binds no result, so later references cannot reach it.
    Named {
        actor: PlayerSet,
        form: Named,
    },
    /// `separator` splits `objects` into two piles and `chooser` picks one,
    /// which is the result; the other pile is what `objects` still holds.
    SeparatePiles {
        separator: PlayerRef,
        chooser: PlayerRef,
        objects: ObjectSet,
        /// When given, these are each pile's visibility during the choice.
        visibility: Option<PileOrientations>,
    },
    /// One flip of one coin (705). Branches read it through `Condition::CoinFlip`.
    FlipCoin {
        player: PlayerRef,
        protocol: CoinProtocol,
    },
    /// One receipt standing for whichever of these alternative branch results
    /// was made. Operands must belong to one compatible enclosing choice group;
    /// this does not concatenate ordinary object lists or expose arbitrary
    /// private results. Reused numeric labels can denote several alternatives.
    JoinResults {
        results: Vec<ResultId>,
    },
    /// Changes that stay with the object through zones, for the rest of the
    /// game. Alchemy's "perpetually", as Forge's `Effect` with `Duration$ Permanent`.
    CreatePerpetualEffect {
        objects: ObjectSet,
        changes: Vec<Change>,
    },
    /// An emblem in the command zone with these abilities (114).
    CreateEmblem {
        actor: PlayerSet,
        abilities: Vec<Ability>,
    },
    /// As Forge's `MoveCounter` with `Source$`, `Defined$` and `CounterNum$`. The
    /// actor divides the counters among `to` when it is more than one object.
    MoveCounters {
        actor: PlayerSet,
        from: ObjectSet,
        to: ObjectSet,
        kind: Option<crate::counter::CounterKind>,
        amount: MovedCounters,
    },
    /// Each object gets as many of these counters again; no `kind` means each kind.
    DoubleCounters {
        objects: ObjectSet,
        kind: Option<crate::counter::CounterKind>,
    },
    /// Creates a named card from outside the game in this zone (Alchemy).
    Conjure {
        actor: PlayerSet,
        card: ConjuredCard,
        count: Expr,
        /// Whose card/zone, when it isn't `actor`'s. Separate from an entering
        /// controller override in the battlefield arrival.
        owner: Option<PlayerRef>,
        destination: ConjureDestination,
    },
    /// Choose values under explicit cardinality and terms. Reads go through
    /// `ObjectFilter::Chosen`, `Change::ChosenType` or `Expr::ChosenNumber`.
    ChooseValue {
        choosers: PlayerSet,
        kind: ValueKind,
        terms: ChoiceTerms,
    },
    /// Choose one of these power/toughness adjustments.
    ChoosePowerToughness {
        player: PlayerRef,
        options: Vec<(i64, i64)>,
    },
    /// Reveal from the top of `library` until the revealed cards satisfy these
    /// group constraints. The result is every revealed card in order.
    RevealUntilGroup {
        library: PlayerRef,
        constraints: Vec<SelectionConstraint>,
    },
    /// A rules-defined action with a meaning of its own, with what it acts on.
    /// Yields what the row it came from yields.
    Keyword {
        actor: PlayerSet,
        action: KeywordAction,
    },
    /// The top card of `actor`'s library moves if it is one of `cards`, as
    /// "reveal the top card; if it's a land, put it into your hand".
    MoveTopCard {
        actor: PlayerSet,
        cards: ObjectFilter,
        reveal: bool,
        destination: MovementDestination,
    },
    /// Pay as much of this as `actor` chooses, for later "that much".
    PayAnyAmount {
        actor: PlayerSet,
        resource: PaidResource,
    },
    /// `actor` reveals from hand. No `count` is every matching card.
    RevealFromHand {
        actor: PlayerSet,
        cards: ObjectFilter,
        count: Option<Expr>,
        at_random: bool,
    },
    /// One keyword action on each of a set. No `until` is the action's own
    /// duration: for goad, until `actor`'s next turn (CR 701.38a).
    KeywordEach {
        actor: PlayerSet,
        action: ObjectKeywordAction,
        objects: ObjectSet,
    },
    /// Copy a spell or ability on the stack `times` times, as Forge's
    /// `CopySpellAbility`. Exceptions modify the copies' copiable values;
    /// later continuing changes belong in their own instructions. Copying one
    /// known spell for one player exposes the created spell as result index 0
    /// in `After`. Its receipt contains no object if the copy was not made.
    CopyOnStack {
        actor: PlayerSet,
        object: ObjectRef,
        times: Expr,
        targets: NewTargets,
        exceptions: Vec<CopyException>,
        /// The card that goes onto the stack as the copy, when one does.
        card: Option<ObjectRef>,
    },
    /// Change what a spell or ability targets, as Forge's `ChangeTargets`.
    Retarget {
        actor: PlayerSet,
        object: ObjectRef,
        targets: NewTargets,
        /// Trigger abilities suppressed for target changes emitted here.
        /// Match the would-be trigger, independently of the retargeted object
        /// and even if the retargeting ability's source is no longer present.
        suppress_triggers: Option<Box<ObjectFilter>>,
    },
    /// Each clashing player reveals; `won` runs if `actor` won, else `lost`
    /// (CR 701.30). Inside these, `PlayerRef::ClashOpponent` is the opponent.
    Clash {
        actor: PlayerSet,
        opponents: PlayerSet,
        won: Vec<Program>,
        lost: Vec<Program>,
    },
    /// Draft a card from the identified spellbook, `times` times, into hand.
    /// `spellbook` is its explicit book key: either a card-associated book or
    /// a named book such as Beleren. Its contents come from the reviewed book
    /// catalog; the key is never silently replaced by the source card's name.
    DraftFromSpellbook {
        actor: PlayerSet,
        spellbook: String,
        times: Expr,
    },
    /// CR 701.38: each voter votes for one option. Votes in the same
    /// resolution are counted together by `Expr::Votes` and `Condition::MostVotes`.
    Vote {
        actor: PlayerSet,
        ballot: Ballot,
        secret: bool,
    },
    /// CR 701.40, 701.58: a card becomes a face-down 2/2, with ward {2} if cloaked.
    Manifest {
        actor: PlayerSet,
        source: ManifestSource,
        cloak: bool,
        entry: BattlefieldArrival,
    },
    AbandonScheme {
        actor: PlayerSet,
    },
    /// Puts a sticker on each object, chosen from the sheet unless named.
    PutSticker {
        actor: PlayerSet,
        objects: ObjectSet,
        name_only: bool,
    },
    /// The player may begin the game with this card on the battlefield.
    BeginOnBattlefield {
        actor: PlayerSet,
        flags: Box<Operand>,
    },
    /// Effects on objects or on spells that match, for `until` when it is
    /// not the whole game. `effects` name what each gets.
    EffectOn {
        subject: EffectSubject,
        effects: Vec<Operand>,
        until: Option<Duration>,
    },
    /// A rule of the game changes for `until`.
    GameEffect {
        until: Duration,
        effect: Box<Operand>,
    },
    /// The actor chooses which of `attachments` to attach to one of `hosts`.
    AttachChosen {
        actor: PlayerSet,
        attachments: ObjectSet,
        count: Count,
        hosts: ObjectSet,
    },
    DrawUpTo {
        players: PlayerSet,
        amount: Expr,
    },
    /// Each player keeps `keep` of `objects` and sacrifices the rest.
    SacrificeAllBut {
        players: PlayerSet,
        objects: ObjectSet,
        keep: Expr,
    },
    /// Something the actor does to one other player.
    TowardPlayer {
        actor: PlayerSet,
        action: PlayerPairAction,
        player: PlayerRef,
    },
    /// CR 702.169 keeps intensity on cards, so it follows them through zones.
    Intensify {
        cards: ObjectFilter,
        owner: PlayerRef,
    },
    /// A fixed-size batch, including a counted single coin. Its receipt is a
    /// collection, distinct from the scalar receipt of FlipCoin.
    FlipCoins {
        players: PlayerSet,
        count: Expr,
        protocol: CoinProtocol,
    },
    /// Finds a matching card from outside the game and puts it into hand.
    Wish {
        actor: PlayerSet,
        filter: ObjectFilter,
        reveal: bool,
    },
    /// Puts on `to` the counters that are on `from`, which keeps them.
    DuplicateCounters {
        from: CounterSource,
        to: Recipients,
        copies: CounterCopies,
        /// Only this kind.
        kind: Option<crate::counter::CounterKind>,
    },
    /// Picks at random among these options, with no one choosing.
    ChooseAtRandom {
        kind: ValueKind,
        options: Vec<Operand>,
    },
    /// The actor picks one of these instruction lists; `villainous` lets each
    /// following opponent's pick apply in turn (CR 701.55).
    ChooseAction {
        actor: PlayerSet,
        options: Vec<Operand>,
        villainous: bool,
    },
    /// Each player discards down to `keep` cards of their choice.
    DiscardAllBut {
        players: PlayerSet,
        keep: Expr,
    },
    /// The player may pay `cost` up to `at_most` times. `Expr::Performed` reads
    /// how many times they did.
    PayRepeatedly {
        player: PlayerRef,
        cost: Cost,
        at_most: Expr,
    },
    /// Simultaneous action clauses under one enclosing instruction/result
    /// boundary. Clauses have no independent result IDs; this differs from an
    /// instruction `Group` and from ordered clauses in `InOrder`.
    Together(Vec<Operation>),
    /// Execute a single action `times` times under one instruction/result
    /// boundary. This is a fixed count, unlike a repeatable instruction program
    /// that requests another run by reaching `RepeatProcess`.
    Repeat {
        times: Expr,
        body: Box<Operation>,
    },
    TurnFaceDownAs {
        objects: ObjectSet,
        as_creature: FaceDownAs,
    },
    /// Two things trade places, for good unless `until` says otherwise.
    Exchange {
        kind: ExchangeKind,
        first: Box<Operand>,
        second: Box<Operand>,
        until: Option<Duration>,
    },
    /// Secret choices or votes of this kind become known.
    RevealChoices {
        kind: ValueKind,
    },
    /// A coin series with explicit repetition and stopping. Per-object series
    /// retain the association of each object with its own coin.
    FlipCoinSeries {
        players: PlayerSet,
        protocol: CoinProtocol,
        repetition: CoinRepetition,
    },
    /// `hosts` may be objects or players; with `each_host`, each gets `count`.
    AttachEach {
        actor: PlayerSet,
        attachments: ObjectSet,
        count: Option<Count>,
        hosts: Recipients,
        each_host: bool,
    },
    CopyEach {
        actor: PlayerSet,
        objects: ObjectFilter,
        targets: NewTargets,
    },
    RetargetEach {
        actor: PlayerSet,
        objects: ObjectFilter,
        targets: NewTargets,
    },
    /// Gain control of a spell, whose targets then change.
    TakeSpell {
        actor: PlayerSet,
        object: ObjectRef,
        targets: NewTargets,
    },
    SetX {
        object: ObjectRef,
        value: Expr,
    },
    ChangeCombat {
        change: CombatChange,
    },
    /// Actions done by these players, or by one of them if `any_one`.
    /// `optional` lets the acting player decline ("an opponent may …");
    /// `otherwise` follows when they did. When someone else decides whether
    /// they act ("you may have target player …"), that choice is an
    /// `Instruction::Optional` with its decider around the action instead.
    /// Inside `body`, `PlayerRef::Acting` is the player doing the actions, as in
    /// `EachPlayer`, and `AbilityController` stays the ability's controller.
    /// When the controller is the one acting, both name the same player.
    /// This rules-defined player-action policy has one enclosing receipt; it is
    /// not the explicit bound instruction program in `ForEachPlayer`.
    PlayersDo {
        players: PlayerSet,
        any_one: bool,
        optional: bool,
        /// One successful performance per turn for this ability. A declined
        /// offer or an unpayable required cost does not spend it; triggering
        /// itself remains unlimited. Optionality and payment replacement follow
        /// the contained program, including CR 118.11-12.
        once_each_turn: bool,
        body: Vec<Operand>,
        otherwise: Vec<Operand>,
    },
    /// A boon: a trigger on the player, used up after `times` uses.
    CreateBoon {
        actor: PlayerSet,
        event: Box<EventSpec>,
        condition: Option<Box<Condition>>,
        times: Expr,
        body: Box<Operand>,
    },
    AddPhases {
        actor: PlayerSet,
        phases: AddedPhases,
        count: Expr,
        at_start: Option<Box<Operand>>,
        /// Legacy records can omit the anchor. If the specified phase has
        /// already passed, the operation inserts nothing.
        anchor: Option<TurnPartAnchor>,
    },
    /// Choose any number of objects and pay `cost` for each.
    ChooseAndPay {
        actor: PlayerSet,
        objects: ObjectSet,
        cost: Cost,
    },
    /// Forge's `DividedAsYouChoose$`.
    DistributeCounters {
        amount: Expr,
        kind: crate::counter::CounterKind,
        objects: ObjectSet,
        any_number: bool,
        /// Eligible members of the recipient pool that must receive at least
        /// one counter whenever the amount is positive.
        required: Option<ObjectSet>,
    },
    /// `amount` is read for each object, and may be fewer if `up_to`.
    PutCountersEach {
        amount: Expr,
        kind: crate::counter::CounterKind,
        objects: ObjectSet,
        up_to: bool,
    },
    PutChosenCounters {
        objects: ObjectSet,
        choice: CounterChoice,
    },
    /// Forge's `Meld`.
    Meld {
        objects: ObjectSet,
        into: String,
        entry: BattlefieldArrival,
    },
    PutStickers {
        actor: PlayerSet,
        /// None lets the actor pick.
        kind: Option<StickerKind>,
        objects: ObjectSet,
        amount: Option<Expr>,
        /// Distributed among any number of them.
        any_number: bool,
        /// Only a sticker whose ticket cost compares this way, put on without
        /// paying that cost.
        ticket_cost: Option<(Comparison, Expr)>,
    },
    /// Forge's `TwoPiles`, for any number of piles.
    Piles {
        actor: PlayerSet,
        objects: ObjectSet,
        count: Option<Expr>,
        names: Vec<String>,
        chooser: Option<PlayerSet>,
    },
    ChoosePile {
        actor: PlayerSet,
        from: Option<PlayerSet>,
        random: bool,
        names: Vec<String>,
        object: Option<ObjectRef>,
        /// Where the chosen pile goes.
        then: Option<Destination>,
    },
    /// Remembers a value for later, as Forge's `Remember` and `NoteCounters`.
    Note(NoteKind),
    /// Forge's `Bid`.
    Bid {
        players: PlayerSet,
        start: Option<Expr>,
    },
    Guess {
        actor: PlayerSet,
        object: Option<ObjectRef>,
        filter: Option<ObjectFilter>,
        player: Option<PlayerRef>,
    },
    /// Forge's `Seek`.
    Seek {
        actor: PlayerSet,
        cards: Vec<ObjectFilter>,
        count: Expr,
        top: Option<Expr>,
    },
    DrawThenDiscard {
        players: PlayerSet,
        draw: Expr,
        discard: Expr,
    },
    RedistributeLife(PlayerSet),
    /// Looking at a hand and taking a card from it.
    PickFromHand {
        actor: PlayerSet,
        player: PlayerRef,
        filter: ObjectFilter,
        count: Count,
        then: HandPick,
    },
    /// Do `action`, then a reflexive trigger on what came of it (603.12).
    WithReflexive {
        action: Box<Operation>,
        when: ReflexiveWhen,
        body: Box<Operand>,
    },
    /// The resolving ability's controller gives these objects to one eligible
    /// player. A singleton player set already identifies the recipient.
    GiveControl {
        players: PlayerSet,
        objects: ObjectSet,
        until: Option<Duration>,
    },
    AnyPlayerMayPay {
        players: PlayerSet,
        mana: Vec<Operand>,
        unpaid: Vec<Operand>,
        paid: Vec<Operand>,
    },
    PlayersPayRepeatedly {
        players: PlayerSet,
        cost: Cost,
        at_most: Expr,
    },
    /// Forge's `UnlessCost` on a delayed trigger.
    DelayedUnlessPaid {
        event: Box<Operand>,
        body: Box<Operand>,
        payer: PlayerRef,
        mana: Box<Operand>,
    },
    /// Each eligible fighter fights each eligible opposing object, as one
    /// simultaneous damage exchange.
    FightEach {
        fighters: ObjectSet,
        others: ObjectSet,
    },
    /// Each of these players does one action; inside it `PlayerRef::Acting` is
    /// that player. One enclosing instruction owns the result. Use
    /// `Instruction::ForEachPlayer` for an explicitly bound instruction program
    /// whose choices are collected before simultaneous player actions.
    EachPlayer {
        players: PlayerSet,
        action: Box<Operation>,
    },
    Populate {
        actor: PlayerSet,
        entry: BattlefieldArrival,
    },
    ReduceSpeed {
        player: PlayerRef,
        amount: Expr,
        floor: Expr,
    },
    /// Up to this many counters, never taking the object past `at_most` of the kind.
    PutCountersCapped {
        amount: Expr,
        kind: crate::counter::CounterKind,
        object: ObjectRef,
        at_most: Expr,
    },
    /// Mills one at a time until a matching card or `at_most` cards have been milled.
    MillUntil {
        actor: PlayerSet,
        cards: ObjectFilter,
        at_most: Expr,
    },
    /// One of the players or planeswalkers this player is attacking.
    ChooseDefender {
        actor: PlayerSet,
        attacker: PlayerRef,
    },
    /// This action once for each object; inside it `ObjectRef::Affected` is that object.
    EachObject {
        objects: ObjectSet,
        action: Box<Operation>,
    },
    /// For each kind of counter among `among`, `actor` does one of `options`,
    /// or may do none if `optional`. As Forge's `AddOrRemoveCounter` with
    /// `EachExistingCounter$` and `PutCounter` with `AltChoiceForEach$`.
    EachCounterKind {
        actor: PlayerSet,
        among: ObjectSet,
        options: Vec<CounterStep>,
        optional: bool,
    },
    /// The X announced for this spell or ability has to compare this way.
    LimitX {
        test: NumberTest,
    },
    /// The game restarts, `keep` stays where it is, and `then` happens in the
    /// new game, as Forge's `RestartGame`.
    RestartGame {
        keep: ObjectSet,
        then: Box<Operation>,
    },
    /// This action for each number from `from` through `to`; inside it
    /// `GameValue::EachValue` is that number.
    EachNumber {
        from: Expr,
        to: Expr,
        action: Box<Operation>,
    },
    /// Resolve these selections at this operation's lexical execution point,
    /// then execute its action. Bindings are local; the action supplies the
    /// enclosing instruction's result without substituting a pre-move identity.
    WithSelections {
        steps: Vec<SelectionStep>,
        action: Box<Operation>,
    },
    /// Ordered clauses, distinct from a simultaneous Together group. Each
    /// clause observes the state left by the preceding clause. The enclosing
    /// effect supplies one receipt; clauses do not publish named intermediate
    /// receipts. Use an instruction `Group` when each action needs its own result.
    InOrder(Vec<Operation>),
    /// Remove damage marked on the specified permanents. This neither taps
    /// them nor removes them from combat as regeneration would.
    RemoveMarkedDamage {
        objects: ObjectSet,
    },
    /// A temporary modifier of triggering. Separate applications each
    /// add their own trigger rather than copying an existing stack object.
    CreateTriggerRule {
        abilities: ObjectFilter,
        rule: TriggerRule,
        duration: Duration,
    },
    /// Exile the current top card one at a time, applying replacement effects
    /// and completing each move before examining the next. Stop after actual
    /// exile arrivals satisfy `stop`, or when the library is empty. Check the
    /// initial empty receipt before the first move, so a nonpositive threshold
    /// or zero required matches stops immediately. A move redirected elsewhere
    /// is not an exile arrival. If a replacement leaves
    /// the same top card in place, normal rules for loops apply. The result's
    /// transition receipt contains only successful moves to exile, in order;
    /// its before and after views are those moves' pre-move and exile-arrival
    /// identities, never attempted inputs redirected elsewhere.
    ExileLibraryUntil {
        actor: PlayerRef,
        library: PlayerRef,
        stop: ExileLibraryStop,
    },
    /// Randomly select at most one matching Oracle definition. The receipt is
    /// definition data, not an object, a card in a zone, or a target. Empty
    /// query results produce an empty selection. Catalog lookup is external.
    /// CardsInOracle::Matching takes a Filter evaluated against each Oracle
    /// definition, including its printed colors and card characteristics.
    /// CardsInOracle::EternalLegal is the host catalog's reviewed Eternal
    /// eligibility as of evaluation, not a hardcoded single format. Hosts
    /// provide the applicable format/category and banned-list policy; absent
    /// such data the query is unresolved rather than an unrestricted pool.
    ChooseOracleDefinitionAtRandom {
        chooser: PlayerRef,
        cards: Operand,
    },
    /// Make an ephemeral castable card copy of the selected definition, owned
    /// by actor, available to this resolution. An empty selection makes none.
    /// This is neither a physical sideboard card nor a battlefield token.
    CopyOracleDefinition {
        actor: PlayerRef,
        selection: ResultId,
    },
    /// Reveal the acting player's planar deck from the top until `planes`
    /// distinct plane-card occurrences have been revealed or it is exhausted.
    /// Simultaneously planeswalk to all revealed plane cards, putting each
    /// previously face-up plane or phenomenon on the bottom of its owner's
    /// planar deck once, then return all other revealed cards to the revealing
    /// player's same deck bottom in `return_order` (CR 701.31b).
    /// Before the simultaneous move, install `destination_trigger_rule` for
    /// the actual destination plane incarnations, so it applies to their own
    /// planeswalk-to triggers. It applies to abilities of each such plane,
    /// while that incarnation remains the same object, independently of the
    /// other destination. Include its own planeswalk-away triggers as it leaves,
    /// using event-time information; a later new incarnation is not linked.
    /// The rule is an effect of this operation, not a granted ability of either plane.
    PlanarRevealAndPlaneswalk {
        player: PlayerRef,
        planes: Expr,
        return_order: PlanarReturnOrder,
        destination_trigger_rule: Option<TriggerRule>,
    },
    /// Search the indicated planar deck for up to one plane satisfying the
    /// predicate. The receipt records the actual choice and its deck; it is
    /// empty if none was chosen. It retains the selected plane through an
    /// intervening shuffle without inventing a physical-copy identity rule.
    SearchPlanarDeck {
        searcher: PlayerRef,
        deck: PlanarDeckSelector,
        eligibility: PlanarPlaneEligibility,
    },
    /// Shuffle the indicated planar deck, independently of search success.
    ShufflePlanarDeck {
        deck: PlanarDeckSelector,
    },
    /// Planeswalk to the selected plane of this visible planar search receipt.
    /// If the receipt selected no plane, there is no destination action. Old
    /// face-up planes and phenomena go to their respective owners' decks.
    PlaneswalkToSearchedPlane {
        player: PlayerRef,
        search: ResultId,
    },
    /// Each listed player independently chooses exactly one option. If secret,
    /// no other player sees any choice before all have been made; when reveal
    /// is true, all choices are revealed together. The assignments belong to
    /// the exact face-up visit of `plane` and cease when it turns face down;
    /// they do not carry to later visits or other copies. If it is already
    /// face down, choices and any reveal still occur but no affiliation persists.
    /// Players who enter later receive no assignment unless explicitly assigned.
    ChoosePlaneAffiliations {
        plane: ObjectRef,
        players: PlayerSet,
        options: Vec<String>,
        secret: bool,
        reveal: bool,
    },
    /// Beginning with `starting_with`, each listed player may make a suggestion
    /// on one of these topics before the next player is offered the choice.
    /// The result records exactly the players who made a qualifying suggestion.
    CollectPlayerSuggestions {
        players: PlayerSet,
        starting_with: PlayerRef,
        topics: Vec<SuggestionTopic>,
    },
    /// Each player secretly chooses one option; reveal all choices together,
    /// then assign each player's chosen affiliation to that player for the
    /// current visit of this exact plane while `duration_player` is on it.
    /// Choices and reveal still occur if that duration has already ended,
    /// but no assignment persists.
    ChooseRevealThenJoinPlaneAffiliations {
        plane: ObjectRef,
        players: PlayerSet,
        options: Vec<String>,
        duration_player: PlayerRef,
    },
    /// Make `player` the head chef, an independent designation rather than the
    /// monarch. It follows the monarch protocol (including combat-damage
    /// transfer, succession on leaving, and retained triggered ability
    /// controller), except the designation's own end-step trigger creates one
    /// Food token instead of drawing. The game may have both designations on
    /// different players; becoming one does not change the other.
    BecomeHeadChef {
        player: PlayerRef,
    },
    /// Join the Ravnican guild identified by the colors of the matched spell
    /// at the event, retaining those colors even if the spell later changes or
    /// leaves the stack. The guilds are Azorius (white-blue), Dimir (blue-black),
    /// Rakdos (black-red), Gruul (red-green), Selesnya (green-white), Orzhov
    /// (white-black), Izzet (blue-red), Golgari (black-green), Boros (red-white),
    /// and Simic (green-blue); color order is immaterial.
    /// A player has at most one Ravnican guild; membership is player-wide and
    /// persists independently of this source and zones. If the event spell did
    /// not have exactly two colors, no guild is joined. The receipt records
    /// whether a different, previously joined Ravnican guild was left.
    JoinRavnicanGuildFromEventSpell {
        player: PlayerRef,
    },
    /// One eligible chooser selects the candidate card with their favorite art.
    /// An outside-game chooser, when allowed, remains external to the game.
    /// The result is empty if there is no eligible option or chooser.
    ChooseFavoriteArt {
        in_game_choosers: PlayerSet,
        allow_outside_game: bool,
        cards: ObjectSet,
    },
    /// `actor` clashes once with each opponent. Each pair follows CR 701.30:
    /// simultaneous reveals, APNAP top/bottom choices, then simultaneous
    /// placement, with a winner only for a strictly greater revealed mana value.
    /// If the overlapping clashes cannot happen simultaneously, process the
    /// affected opponents in APNAP order under CR 608.2f; do not merge reveals.
    /// After all clashes, run `on_winner` for each individual winning result,
    /// binding ClashWinner and ClashWinningCard to that result only. A tie
    /// yields no winner program. Apply CR 608.2f to any non-simultaneous winner
    /// actions, without substituting a later clash's winner or card.
    ClashEachOpponent {
        actor: PlayerRef,
        on_winner: Program,
    },
    /// The giver may choose one of their eligible cards outside the game and
    /// one recipient, then give that person physical ownership of the card.
    /// The transfer persists independently of the game and can be changed by
    /// another gift. Only a completed gift emits GivesGift and runs `on_gift`.
    GiftOutsideCard {
        giver: PlayerRef,
        recipients: PlayerSet,
        eligible: ObjectFilter,
        on_gift: Program,
    },
    /// Adds units of a printed symbol resource to each listed player. The
    /// resource is player-held, distinct from mana, counters, and other symbols.
    GainPrintedResource {
        players: PlayerSet,
        resource: PrintedResource,
        amount: Expr,
    },
    /// Search this library for a qualifying card with the searcher's favorite
    /// illustration. The result has the same selection and search visibility
    /// as a regular search. The preference belongs to the searching player.
    SearchForFavoriteArt {
        searcher: PlayerRef,
        library_owner: PlayerRef,
        qualifying: ObjectFilter,
    },
    /// Play a subgame under the ordinary subgame rules. If an agreement is
    /// required, the subgame starts only once everyone in that set consents.
    /// Retained objects stay in the main game. The receipt records whether
    /// the subgame happened and its outcome for each participating player.
    StartSubgame {
        agreement: Option<PlayerSet>,
        retain_in_main: Vec<ObjectRef>,
    },
    /// During resolution, instruct `actor` to activate the abilities of the
    /// selected `holders` whose written activation cost exactly matches
    /// `written_cost`. This is an activation, not a copy or direct execution:
    /// each actual activation has its own holder, activator, announced choices,
    /// stack identity, and normally calculated and paid modified total cost.
    /// The resolving instruction supplies the action opportunity; it does not
    /// grant a general priority window or waive other activation restrictions.
    /// `policy` makes source-unspecified execution details explicit rather than
    /// treating failed attempts or selected sources as successful activations.
    ActivateMatchingAbilitiesInResolution {
        actor: PlayerRef,
        holders: ObjectSet,
        written_cost: Cost,
        policy: InstructedActivationPolicy,
    },
    /// Ask the host-defined Arena draft protocol for exactly one actual ability
    /// for each requested loyalty cost, in request order. The catalog and offer
    /// protocol come from the exact source printing and ability, not an assumed
    /// pool of existing planeswalker abilities or a card spellbook. The result
    /// contains those selected abilities, preserving their costs and bodies.
    /// If the catalog/protocol is unavailable, the draft is unresolved; never
    /// invent offers, fabricate a choice, or silently skip a requested cost.
    DraftExternalLoyaltyAbilities {
        actor: PlayerRef,
        catalog: ExternalAbilityDraftCatalog,
        costs: Vec<Expr>,
    },
    /// Give each actual recipient of this placement the specified subtype sets
    /// while its current incarnation retains a counter of this kind. The
    /// creature set applies to a creature that isn't a land, and the land set
    /// to a land that isn't a creature. No effect starts on objects that did
    /// not receive this placement. Once the recipient loses its last counter of
    /// this kind, the effect ends. A missing dual-type policy records what
    /// the wording leaves open for an object that is both.
    GrantSubtypeSetsWhileCounter {
        placement: ResultId,
        counter: crate::counter::CounterKind,
        creature_types: CreatureTypeSet,
        land_types: LandTypeScope,
        dual_type: Option<DualSubtypePolicy>,
    },
    /// Request an observable action from the physical or digital table. How
    /// the table carries it out is outside the card definition.
    PerformPhysicalAction {
        actor: PlayerRef,
        action: PhysicalAction,
    },
    /// Offer the optional cost to eligible players in APNAP order. Stop on
    /// the first chosen payment or when each player declined or cannot pay.
    /// Inside an object loop, the payment receipt belongs to that object.
    FirstWillingPayment {
        players: PlayerSet,
        cost: Cost,
    },
    /// Record the player on this exact incarnation for NotedFor reads.
    NotePlayerFor {
        object: ObjectRef,
        player: PlayerRef,
    },
    /// Assign ownership of this in-game card incarnation to the specified player.
    AssignOwner {
        object: ObjectRef,
        owner: PlayerRef,
    },
    /// Snapshot the objects. Each player, in APNAP order, chooses a subset
    /// of the objects still unclaimed, with one instance of the cost per
    /// object. Each set of commitments must be payable together. Choices
    /// reserve objects until all decisions are made and payments are made
    /// together. `ObjectSet::Unpaid` reads the objects nobody paid for
    /// and preserves their original views (CR 101.4, 118.12a).
    AllocateObjectPayments {
        players: PlayerSet,
        objects: ObjectSet,
        cost: Cost,
        /// Only the controller in each selected object's view may pay for it.
        controllers_only: bool,
    },
    /// Offer each player the stated number of optional payments. In APNAP
    /// order, each player completes all their choices before the next player.
    /// Choices reserve resources, so a card or permanent cannot be chosen
    /// twice. Apply the chosen payments and the action for each declined or
    /// impossible offer together. The binding identifies the player making
    /// that offer's choice in both the cost and the declined action.
    /// The payment receipt records which players accepted at least one offer,
    /// even if a chosen action's result is prevented or redirected.
    BatchOptionalPayments {
        players: PlayerSet,
        opportunities: Expr,
        binding: LoopBinding,
        cost: Cost,
        declined: Option<Box<Operation>>,
    },
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, bincode::Encode, bincode::Decode,
)]
pub enum SuggestionTopic {
    LocalRestaurant,
    LocalTouristAttraction,
}

/// Tests only actual exile arrivals, using each card's characteristics as it
/// arrives. The required count or threshold is evaluated when the operation begins.
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum ExileLibraryStop {
    Matching { filter: ObjectFilter, count: Expr },
    CumulativeAtLeast { property: Property, threshold: Expr },
}

impl Program {
    pub fn empty() -> Self {
        Self {
            instructions: Vec::new(),
        }
    }
}

impl Operation {
    pub fn action(&self) -> &Operation {
        match self {
            Self::WithSelections { action, .. } => action.action(),
            other => other,
        }
    }
}

/// A procedure, not an exclusive universe of observable outcomes. Called coins
/// have physical faces too, and replacement effects can change winning/losing.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, bincode::Encode, bincode::Decode,
)]
pub enum CoinProtocol {
    Called,
    Uncalled,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct PileOrientations {
    pub first: PileVisibility,
    pub second: PileVisibility,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PileVisibility {
    FaceUp,
    FaceDown,
}

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum CoinExtent {
    Count(Expr),
    Objects(ObjectSet),
}

/// Checked after a flip. LoseOrPlayerStops offers a choice only after a win.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum CoinStop {
    Lose,
    PlayerStops,
    LoseOrPlayerStops,
}

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum CoinRepetition {
    Count(Expr),
    EachObject(ObjectSet),
    UpTo { extent: CoinExtent, stop: CoinStop },
    Until(CoinStop),
}

/// How the owner orders the returned non-destination planar cards.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PlanarReturnOrder {
    Chosen,
    Random,
}

/// Which planar deck is meant, without conflating shared and personal decks.
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PlanarDeckSelector {
    /// In a shared-deck game use the shared deck; otherwise use this player's
    /// own planar deck. The same resolution is used for search and shuffle.
    ApplicableTo(PlayerRef),
}

/// An explicitly scoped personal-history condition on candidate plane cards.
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PlanarPlaneEligibility {
    Any,
    NeverPlaneswalkedTo {
        traveler: PlayerRef,
        history: PersonalVisitWindow,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum PersonalVisitWindow {
    /// The named real player's history across games, including the current
    /// one, supplied by an external personal visit record. Plane identity and
    /// comparison come from that record; no physical-card or name inference is
    /// implied. Missing history is unknown, not an empty visit history.
    Lifetime,
}

/// Unspecified parts of a multi-ability activation instruction. These are
/// unresolved source policy, not permission to choose an arbitrary answer.
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct InstructedActivationPolicy {
    pub ordering: InstructedActivationOrdering,
    pub multiple_matches: InstructedAbilityMultiplicity,
    pub unpayable: InstructedActivationFailure,
}

#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum InstructedActivationOrdering {
    UnspecifiedBySource,
}
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum InstructedAbilityMultiplicity {
    UnspecifiedBySource,
}
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum InstructedActivationFailure {
    /// Perform as much of the instruction as possible (CR 608.2c); the
    /// source leaves selection and ordering among competing payable activations
    /// unspecified when resources cannot cover every matching activation.
    AsMuchAsPossibleSelectionUnspecified,
}

/// The source-defined external Arena ability catalog and offer protocol.
#[derive(Clone, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum ExternalAbilityDraftCatalog {
    /// The actual source printing, its zero-based printed ability and the
    /// zero-based instruction within that ability. Host provenance is required
    /// even if the source is a copy; absent provenance remains unresolved.
    SourcePrintingAbility {
        source: ObjectRef,
        ability_index: u16,
        instruction_index: u16,
    },
}

/// Which subtype sets apply when an object is both a creature and a land.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum DualSubtypePolicy {
    Both,
    LandOnly,
}
