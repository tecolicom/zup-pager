#!/usr/bin/env perl
# Make data/color.jsonl: the results of Term::ANSIColor::Concise.
# usage: gen-color.pl path/to/ANSI-Tools > data/color.jsonl
use v5.26;
use warnings;
use utf8;
use Cwd qw(abs_path);
use File::Basename qw(dirname basename);
use File::Temp qw(tempdir);

my($here, $tools, @lib);
BEGIN {
    $here  = dirname(dirname(abs_path($0)));
    $tools = abs_path(shift(@ARGV) // die "usage: $0 path/to/ANSI-Tools\n");
    @lib   = ("$here/lib", "$tools/Term-ANSIColor-Concise/lib");
}
use lib @lib;

# the settings come from the records, not from the environment
delete @ENV{grep /^ANSICOLOR|^(?:COLORTERM|NO_COLOR|TAC_COLOR_PACKAGE|RECORD_OUT)$/, keys %ENV};
require RecordColor;
require Graphics::ColorNames;

my %want = ('Term::ANSIColor::Concise' => '3.09', 'Graphics::ColorNames' => 'v3.5.0');
for (sort keys %want) {
    $_->VERSION eq $want{$_} or die "$_: version $want{$_} is required\n";
}
my $json = do { no warnings q(once); $RecordColor::json };
say $json->encode({ meta => { perl => sprintf('%vd', $^V), modules => \%want } });

my $tmp = tempdir(CLEANUP => 1);
my(%seen, @rec);

sub collect {
    my $file = shift;
    open my $fh, '<', $file or die "$file: $!";
    while (<$fh>) {
	my $rec = $json->decode($_);
	my $id = delete $rec->{id};
	$seen{$json->encode($rec)}++ and next;
	my($name, $n) = $id =~ /\A(.*)#(\d+)\z/ or die "$id: bad id\n";
	push @rec, [ $name, $n, $_ ];
    }
}

##
## Calls in the tests of the module
##
chdir "$tools/Term-ANSIColor-Concise" or die "Term-ANSIColor-Concise: $!";
for my $t (sort glob 't/*.t') {
    next if $t =~ /00_compile/;
    my $out = "$tmp/" . basename($t);
    local $ENV{RECORD_OUT} = $out;
    # the module is loaded before the BEGIN blocks of the test set these
    my %env = do { local(@ARGV, $/) = $t; <> =~ /^\s+\$ENV\{(\w+)\} = "([^"]*)";/mg };
    local @ENV{keys %env} = values %env;
    system("$^X @{[ map qq(-I$_), @lib ]} -MRecordColor $t > $tmp/log 2>&1") == 0
	or die "$t failed with the recorder:\n", `tail -20 $tmp/log`;
    collect($out) if -s $out;
}

##
## Generated cases
##
{
    local $ENV{RECORD_OUT} = "$tmp/gen";
    open my $in, '|-', $^X, map("-I$_", @lib), '-MRecordColor', '-' or die;
    binmode $in, ':utf8';
    print $in do { local $/; <DATA> };
    close $in or die "generated cases failed\n";
    collect("$tmp/gen");
}

print $_->[2] for sort { $a->[0] cmp $b->[0] or $a->[1] <=> $b->[1] } @rec;

__DATA__
use v5.26;
use warnings;
use utf8;
use Term::ANSIColor::Concise qw(ansi_code ansi_pair ansi_color color_object);
use Graphics::ColorNames;

srand 20261223;
$SIG{ALRM} = sub { print STDERR "time out\n"; exit 1 };
alarm 600;
# an empty amount of a modifier is taken for 0
$SIG{__WARN__} = sub { warn @_ unless $_[0] =~ /isn.t numeric/ };

# the settings of the module, set with local
{ no strict "refs"; ${"Term::ANSIColor::Concise::$_"} = 0 for qw(RGB24 LINEAR_256 LINEAR_GRAY NO_RESET_EL SPLIT_ANSI NO_CUMULATIVE NO_COLOR) }

sub pick { $_[rand @_] }
sub code   { eval { ansi_code($_[0]) } }
sub object { eval { color_object($_[0]) } }
sub section { $RecordColor::ID = "gen:$_[0]" }

my @c16  = (split(//, 'KRGYBMCW'), split(//, 'krgybmcw'), 'T');
my @c216 = map { sprintf '%d%d%d', $_ / 36, $_ / 6 % 6, $_ % 6 } 0 .. 215;
my @gray = map { sprintf 'L%02d', $_ } 0 .. 25;
my @efct = (split(//, ';NZDPIUFQSHX'), map("~$_", split //, 'DPIUFQSHX'),
	    'U:3', 'U:', 'D:1:2', 'E', '{EL}', '{CUP(1,2)}', '{CUP}', '{SGR(1:2)}', '{EL(1:2)}',
	    '{ED(2)}', '{SGR(0)}', '{SGR}', 'V:48:5:1', 'V:1');
my @names = do {
    my $names = Graphics::ColorNames->new;
    my $obj = tied(%$names) // $names;
    my %key;
    for my $scheme (@{$obj->{_schemes}}) { $key{$_}++ for keys %$scheme }
    sort keys %key;
};

sub hex2 { join '', map { sprintf '%02x', int rand 256 } 1 .. 3 }
sub hexcolor {
    my $n = pick(1, 2, 2, 3, 4);
    my $s = join '', map { sprintf "%0${n}x", int rand(16 ** $n) } 1 .. 3;
    $n == 2 && rand() < .5 ? $s : "#$s";
}
sub tri { sprintf '(%d,%d,%d)', @_ }
sub deccolor { (rand() < .5 ? 'rgb' : '') . tri(map { int rand 256 } 1 .. 3) }
sub hsl { 'hsl' . tri(int rand 361, int rand 101, int rand 101) }
sub lch { 'lch' . tri(int rand 101, int rand 131, int rand 361) }
sub lab { 'lab' . tri(int rand 101, -128 + int rand 256, -128 + int rand 256) }
sub modifier {
    pick(qw(- + = * %)) . pick(split //, 'lysighGrc') . (rand() < .2 ? '' : int rand(rand() < .8 ? 100 : 1000));
}
sub fullcolor {
    my $c = pick(\&hex2, \&hexcolor, \&deccolor, \&hsl, \&lch, \&lab, sub { '<' . pick(@names) . '>' })->();
    $c;
}
sub modified { fullcolor() . join '', map modifier(), 1 .. pick(0, 1, 1, 2) }
sub part {
    pick(sub { pick(@c16) }, sub { pick(@c216) }, sub { pick(@gray) },
	 sub { pick(@efct) }, \&fullcolor, \&modified)->();
}

section('basic');
for my $rgb24 (0, 1) {
    local $Term::ANSIColor::Concise::RGB24 = $rgb24;
    for my $prefix ('', '/', '_', '//', '/_', '_^') {
	code("$prefix$_") for @c16, @c216, @gray;
    }
}

section('effect');
for my $split (0, 1) {
    local $Term::ANSIColor::Concise::SPLIT_ANSI = $split;
    for my $e (@efct, map lc, @efct) {
	code($e);
	code("R$e");
	code("${e}R/W");
    }
}

section('names');
for my $rgb24 (0, 1) {
    for my $linear (0, 1) {
	local $Term::ANSIColor::Concise::RGB24 = $rgb24;
	local $Term::ANSIColor::Concise::LINEAR_256 = $linear;
	code("<$_>") for @names;
    }
}
code($_) for '<DarkSlateGray>', '<dark_slate-gray>', '<Gray50>', '<ff0000>', '<0x123456>', '<nosuch>';

section('hex');
for my $rgb24 (0, 1) {
    local $Term::ANSIColor::Concise::RGB24 = $rgb24;
    for (1 .. 100) {
	code(hex2());
	code(hexcolor());
	code(deccolor());
    }
    code($_) for '(256,0,0)', 'rgb(0,0,300)', '#12345', '#', '(128,128,128)', '808080';
    for my $lg (0, 1) {
	local $Term::ANSIColor::Concise::LINEAR_GRAY = $lg;
	code(sprintf '(%d,%d,%d)', ($_) x 3) for 0 .. 255;
	code(sprintf '(%d,%d,%d)', $_, 0, 255 - $_) for 0 .. 255;
    }
}

section('space');
for (1 .. 600) {
    my $spec = rand() < .3 ? pick(\&hsl, \&lch, \&lab)->() : modified();
    local $Term::ANSIColor::Concise::RGB24 = rand() < .5 ? 1 : 0;
    code($spec);
    object($spec);
}

section('combination');
for (1 .. 2000) {
    my $spec = join '', map { pick('', '', '/', '^', '_') . part() } 1 .. 2 + int rand 3;
    local $Term::ANSIColor::Concise::RGB24 = rand() < .3 ? 1 : 0;
    local $Term::ANSIColor::Concise::SPLIT_ANSI = rand() < .2 ? 1 : 0;
    local $Term::ANSIColor::Concise::LINEAR_GRAY = rand() < .2 ? 1 : 0;
    code($spec);
}

section('invalid');
code($_) for '<nosuch>', 'L26', '(300,0,0)', '{FOO}', 'Rx', '#12345';
my @ascii = map chr, 0x20 .. 0x7e;
for (1 .. 500) {
    code(join '', map pick(@ascii), 1 .. 1 + int rand 3);
}

section('apply');
my @spec = qw(R R/W /544 DE <red> L13);
my @text = ("", "a", "a\n", "a\nb", "\n\n", "a\x{2028}b", "x\e[mY", "x\e[31mY\e[mZ",
	    "x\e[K\e[mY\n", "\e[1mA\e[0mB",
	    # the starts and the ends of the lines and the resets
	    "\e[mX", "\e[m", "\rX", "a\r\nb", "\e[m\e[KX", "X\e[m", "\e[0;m\e[31mX\n");
for my $cumulative (0, 1) {
    for my $reset_el (0, 1) {
	for my $color (0, 1) {
	    local $Term::ANSIColor::Concise::NO_CUMULATIVE = $cumulative;
	    local $Term::ANSIColor::Concise::NO_RESET_EL = $reset_el;
	    local $Term::ANSIColor::Concise::NO_COLOR = $color;
	    for my $spec (@spec) {
		ansi_color($spec, $_) for @text;
	    }
	}
    }
}

section('pair');
for my $reset_el (0, 1) {
    local $Term::ANSIColor::Concise::NO_RESET_EL = $reset_el;
    for my $spec (@spec, qw(/R V:48:5:1 V:38:5:1 E RE {EL}R R{EL} _R /<red> DS), "{CUP(1,2)}", "(1,2,3)/(4,5,6)", '') {
	eval { ansi_pair($spec) };
    }
}
